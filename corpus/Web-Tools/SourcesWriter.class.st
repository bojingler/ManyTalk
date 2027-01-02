"I rewrite the Tonel files of the image's packages after the browser's edits, under manytalk serve --sources-dir <dir> (ADR-021 D.6, D.8; slice WS-E8.4): the command grants one directory — a working copy of corpus/ —, spawns me as an actor over it (spawnOn:, the actor named sources writer; WebTools spawnListenerOn:assetsDir:sourcesDir:) and every connection task hands my reference to its ToolSession, which asks me after every successful code.save and code.removeMethod. My turns are the one writer of the files, so two tabs' changes of one class never write over each other; and each turn renders what the image holds at that moment, so a file always ends with the image's latest state whatever the order of the requests.

What I write. The class's own file, <Package>/<Class>.class.st (its package the class's own, Behavior packageOf:, <Class> the name it was defined under, Behavior nameOf: — since slice WS-K43 and its review never what a class-side package or name answers), and the files of the packages that extend it, <Package>/<Class>.extension.st (a method filed under *Package, the Tonel convention) — only for a package PackageManager knows, loaded or defined (ADR-021 C.6); a class of no package has no file. A file is edited, not regenerated: I read it (fileRead, granted under the same directory), cut it into its header and its methods' chunks as mt_syntax's Tonel reader does (chunksOf:, over the bytes, never character by character: a String's at: is not constant-time once it holds non-ASCII text), and replace, add or remove the chunk of the method that changed, in place, keeping every other byte — the header (the comment, #type, #exportDescriber, the class-side forms, the file's own formatting), the order and the text of the other methods —, so a save shows in a diff as that method's change alone; a method new to the file goes after its last method, one that left it goes with the blank lines before it. The chunk is rendered by code.export's rendering (ToolSession >> tonelOfMethod:of:). Since slice WS-MC5 a comment on a hand-written definition line is no selector to the cut (selectorOfPattern:, as mt_syntax's reader parses the pattern), and a file's new text is read back before it is written — cut as the reader cuts it, every method's chunk under its key, the changed method's chunk parsing as its selector (text:readsBackAs:only:) —, so that the writer never writes a file the next build could not read; the image keeps a change so refused, and the warning says so. A file that does not exist yet is rendered whole (ToolSession >> tonelOfClass:, tonelOfExtensionsOf:inPackage:) — a class or package the image defined —, and an extension file whose last method left keeps its Extension header. Every write replaces the whole file at once (fileWrite: a temporary file renamed over it), so a reader never sees half of one.

The requests (my actor protocol; a ToolSession asks them with request:withArguments: and waits for the reply): syncMethod:side:className:categories: after a method save or removal — the categories are the extension categories the class's methods had before the change (*Package), so that a method that moved out of an extension file leaves it —; syncClass:categories: the whole class's files, the header rendered from the image (definitionOf:, keeping the file's #type and #exportDescriber where the image cannot answer them) and every method chunk made the image's; syncPackage: a package's package.st from PackageManager's record. Each answers a read-only { written. warnings }: the paths written, relative to the directory, and one sentence per file that could not be written or read; a failure never undoes the image's change (the session reports the sentences as the reply's warnings). syncClass: and syncPackage: are the hooks slice WS-E8.2 calls after code.defineClass, a new version and the package operations; a removed class or package cannot be written — fileWrite replaces files and deletes none —, so classRemoved:package: and packageRemoved: answer the sentence naming what to delete by hand.

Under a project (manytalk serve --project; ADR-035 B.4, B.5, the administrator's decision D119; slice WS-AP1) the directory is the project's sources root and I am confined to the application's packages: the host hands me their names (spawnOn:applicationPackages:, applicationPackages), and I write the files of an application package alone — one of those names, or a package defined at run time, which has no other root —, never a file of a package of the kernel's root: a kernel class's own file is left alone when an extension of the application changes it, and a kernel package's package.st is a warning, not a write. ToolSession asks me for the names (applicationPackages) and refuses before effect every change that would alter what the kernel's root defines; I am the second line, so that one image never has two rules. Without a project I write every package PackageManager knows, as before. Since slice WS-K42 my names are the application's as the image holds it: a package the tools define joins them as its package.st is written (syncPackage:, noteApplicationPackage:) and leaves them with its removal (packageRemoved:, forgetApplicationPackage:), so that image_info and the default selection of run_tests name it at once — the one source of the names, which every session asks. A name joins only for a package the registry holds that is the application's anyway (one the host named, or one defined at run time, no package the image was built with), and leaves only once the registry no longer holds it. The host's names stay apart (project): a name of the host's that a removal dropped joins again as soon as the registry holds that package again, however it was defined — by the tools or by an evaluation's own apply: — (rejoinProjectPackages, since the slice's review, n2), and I write its files meanwhile (mayWrite:). So what I answer for a package the registry holds is what it was before the slice — every package of the host's and every one defined at run time the application's (ToolSession >> isKernelPackage:among:, SystemChangeNotifier's image code) —, whoever asks me; the one difference is a package of the host's while the registry holds none of that name, which the tools then take for the kernel's — a refusal for a package that does not exist reads kernel rather than notFound.

Since slice WS-RJ1 (ADR-035 J.3) a unit's snapshot of the sources root is taken in my turn (snapshotUnit:, the host's sourcesSnapshot), so that it never sees half a change; and the host follows each of my writes, so that a comparison of the root before a call (J.7) knows what it should hold.

Since slice WS-MV5 (ADR-035 K.7, K.8; the administrator's decision D140, K6 (b) and K7 (a)) I also follow the files on disk. The host keeps each file's base — the bytes the image last read, wrote or took in there — and refuses a write over a file that changed since (fileWrite's conflict, K.7; my warning then says so and how to go on). I poll the files (poll, pollIfDue, pollPaths:, the host's sourcesDiverged through SystemSources): before every MCP call the endpoint asks me, and while a tab is connected its session asks me every two seconds (pollIntervalMillis; a poll sooner than that is skipped). Each file that differs from its base I cut into chunks — its base's and the disk's — and compare with what the image holds, target by target (targetsOfFile:base:disk:), in time linear in its chunks, once per file's hash, base's hash and code-modification epoch: the host hands me a few files' texts a poll, and a poll compares only what it did not compare before (pollPaths:; the review of the slice, M2): a method, a class's header (its comment and definition), a package's record. A target whose disk version differs from its base and from the image is a change on disk — #disk when the image still holds the base's version, #both when the image changed it too —, which I publish once per version as a record of the writer 'disk' (SystemChange onDisk:…), so that the dependency registry notifies every workspace and view that registered it (K.2, K.3); a file whose every difference is the image's own, or none, I take as its base again (the host's sourcesRebase). What differs stays listed (divergedFiles, diskChangesOf:) until it is taken in (adopted:hash:keep:, after ToolSession's code.loadFromDisk applied the disk's versions — the browser's Load from disk…, the MCP endpoint's adopt_changes) or the file is the image's again; refusalForTargets: is the check a session makes before a code change, which refuses a target whose file changed on disk until then. readOnly answers the process that writes the project when this one serves it read-only (K6 (b), the host's word), which ToolSession refuses every code change with. Since slice WS-MV10 (K.7's take-over) the floor changes while the image runs: every poll reads it again from the host's answer (floorFrom:) — when the writer ended and this process took writing over it opens; when another reader took it over it names the new writer. While the take-over's change journal waits for the MCP endpoint to start it, the host goes on naming the writer before (and says takingOver), so every write stays refused until it records. readOnly reads the floor whenever it is asked; hostFloor answers the host's floor — with takingOver and setAside, where the take-over set aside the session the writer before left without its stop — without changing mine, and refloor reads it again at once (the endpoint asks, once its journal records). holderOf: tells a writer's identity from its description, so that a writer that describes itself anew is no new writer.

What I never do: write outside the directory or any file but those three kinds (the host refuses it whatever I ask: mt_net::sources), write inside a transaction (fileWrite is an external effect, refused before effect), or change the image. The files are the user's working copy: a file edited on disk while the image runs keeps those edits outside the chunk I replace, and the image's version of a method wins inside it. For the tests I am built over another file access than SystemFile (on:files:, RecordingFiles) and used as a plain object, my requests sent directly."
Class {
	#name : #SourcesWriter,
	#superclass : #IdentityObject,
	#instVars : [ 'directory', 'files', 'renderer', 'application', 'applicationNames', 'projectNames', 'diverged', 'announced', 'lastPoll', 'walk', 'floor', 'lastRefusal', 'published', 'compareSteps', 'directories', 'project', 'returned', 'owed', 'owedPackages', 'packageFolders', 'serials', 'returns', 'lastSerial', 'many', 'likeImage', 'newPackages', 'foreign' ],
	#category : 'Web-Tools'
}

{ #category : #constants }
SourcesWriter class >> actorName [
	"The name of the actor manytalk serve --sources-dir spawns; its turns show under it in the processes tool."
	^ 'sources writer'
]

{ #category : #constants }
SourcesWriter class >> writerProtocol [
	"The selectors my actor takes a turn of (acceptsActorMessage:; ADR-017's amendment on an actor's protocol, slice WS-MV6; the audit's group 8): what the sessions and the MCP endpoint ask me, my own poll, and the barrier yourself. Every other — write:to:, instVarAt:put:, perform:with: — is refused before it runs, whoever holds my reference."
	^ #(#syncMethod:side:className:categories: #syncClass:categories: #syncPackage: #headerExtrasOfClassNamed: #packageInFolder: #snapshotUnit: #classRemoved:package: #packageRemoved: #applicationPackages #readOnly #pollForCall #pollIfDue #divergedFiles #filesOnDisk #diskChangesOf: #refusalForTargets: #classFilesOf: #filesOfClasses: #refusedFiles #hasFile: #adopted:hash:keep:taken: #adoptedFiles: #compareNext: #divergedAmong: #writeNewNames: #owedTargets #filesNotRead #writeOwed #writeOwedAtTheEnd #hostFloor #refloor #yourself #returnedOf:)
]

{ #category : #'instance creation' }
SourcesWriter class >> on: aDirectoryString [
	"A writer of the Tonel files under aDirectoryString, the directory the host granted (absolute, as the host resolved it), through SystemFile."
	^ self on: aDirectoryString files: SystemFile
]

{ #category : #'instance creation' }
SourcesWriter class >> on: aDirectoryString files: aFileAccess [
	"A writer of the Tonel files under aDirectoryString through aFileAccess, an object answering read: (a ByteArray, or an Error) and write:contents: (SystemFile, or RecordingFiles in the tests)."
	^ self basicNew setDirectory: aDirectoryString files: aFileAccess
]

{ #category : #'instance creation' }
SourcesWriter class >> on: aDirectoryString files: aFileAccess applicationPackages: someNamesOrNil [
	"A writer of the Tonel files under aDirectoryString through aFileAccess, confined under a project to the packages someNamesOrNil names and those defined at run time (ADR-035 B.5); nil confines nothing."
	^ (self on: aDirectoryString files: aFileAccess) setApplicationPackages: someNamesOrNil
]

{ #category : #'instance creation' }
SourcesWriter class >> newActorBehaviour: aPair [
	"The init turn of the sources writer actor (ADR-017 E.1): a writer through SystemFile over the directory of aPair, a read-only { directory. application package names or nil }."
	^ (self on: (aPair at: 1)) setApplicationPackages: (aPair at: 2)
]

{ #category : #'instance creation' }
SourcesWriter class >> spawnOn: aDirectoryString [
	"Spawn the sources writer actor over aDirectoryString (manytalk serve --sources-dir) and answer its reference, which the listener hands every connection task."
	^ self spawnOn: aDirectoryString applicationPackages: nil
]

{ #category : #'instance creation' }
SourcesWriter class >> spawnOn: aDirectoryString applicationPackages: someNamesOrNil [
	"Spawn the sources writer actor over aDirectoryString and answer its reference; under a project (manytalk serve --project, ADR-035 B.4) someNamesOrNil names the application's packages, a read-only Array of Symbols, to which the writer is confined; nil confines nothing."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec name: self actorName; arguments: { aDirectoryString. someNamesOrNil } asReadOnlyCopy ])) reference
]

{ #category : #initialization }
SourcesWriter >> setDirectory: aDirectoryString files: aFileAccess [
	directory := aDirectoryString.
	files := aFileAccess.
	renderer := ToolSession on: nil.
	diverged := Dictionary new.
	announced := Dictionary new.
	floor := #unknown.
	published := 0.
	likeImage := Set new.
	compareSteps := 0.
	directories := Set new.
	returned := Set new.
	serials := Dictionary new.
	returns := Dictionary new.
	lastSerial := 0.
	many := false.
	owed := Dictionary new.
	owedPackages := Set new.
	newPackages := Set new
]

{ #category : #initialization }
SourcesWriter >> setApplicationPackages: someNamesOrNil [
	self application: (someNamesOrNil isNil ifTrue: [ nil ] ifFalse: [ (someNamesOrNil collect: [ :each | each asSymbol ]) asArray ]).
	project := application.
	projectNames := applicationNames
]

{ #category : #initialization }
SourcesWriter >> application: someSymbolsOrNil [
	"My names in their order, and as a set for everybody who asks whether one is among them: before each change, and for each package in a loop."
	application := someSymbolsOrNil ifNotNil: [ :names | names asReadOnlyCopy ].
	applicationNames := application ifNotNil: [ :names | names asSet ]
]

{ #category : #'actor behaviour' }
SourcesWriter >> acceptsActorMessage: aSelector [
	"As my actor's behaviour, a turn of my protocol alone (writerProtocol; slice WS-MV6)."
	^ self class writerProtocol includes: aSelector
]

{ #category : #'plain data' }
SourcesWriter >> isPlain: anObject [
	"Whether anObject is plain data — nil, a Boolean, an Integer, a Symbol, a String, an Array of such —, told by its class without a message to it (SystemChange class >> isPlainData:; slice WS-MV6, the audit's group 8): a request's names, sources, categories and paths, which my turns, with the file authority, would otherwise send messages to."
	^ SystemChange isPlainData: anObject
]

{ #category : #'plain data' }
SourcesWriter >> notPlainAnswer [
	"What a request of something other than plain data answers: nothing written, a warning saying why (slice WS-MV6)."
	^ self answerWritten: #() warnings: #('the sources writer takes plain data alone: nothing was written')
]

{ #category : #accessing }
SourcesWriter >> directory [
	"The granted directory, as the host resolved it."
	^ directory
]

{ #category : #requests }
SourcesWriter >> applicationPackages [
	"Under a project (ADR-035 B.4): the application's package names, a read-only Array of Symbols, which ToolSession asks for before every change (ToolSession >> applicationPackages); nil without one. Since slice WS-K42 the host's names with the packages the tools defined since and without those they removed (noteApplicationPackage:, forgetApplicationPackage:), a removed name of the host's again once the registry holds its package again (rejoinProjectPackages)."
	self rejoinProjectPackages.
	^ application
]

{ #category : #'application packages' }
SourcesWriter >> rejoinProjectPackages [
	"The review of slice WS-K42, n2: a name of the host's (project) that a removal dropped from my names joins them again, at their end, once the registry holds that package again — defined again through the tools, or by an evaluation's own PackageManager apply:, which writes no file —, so that it is never the kernel's for the tools while it exists. A request to the registry only while such a name is missing."
	| missing held |
	(application isNil or: [ project isNil or: [ project == application ] ]) ifTrue: [ ^ self ].
	missing := project reject: [ :each | applicationNames includes: each ].
	missing isEmpty ifTrue: [ ^ self ].
	held := missing select: [ :each | PackageManager includesPackage: each ].
	held isEmpty ifFalse: [ self application: (application, held) asArray ]
]

{ #category : #'application packages' }
SourcesWriter >> noteApplicationPackage: aPackageName [
	"Under a project (slice WS-K42; ADR-035 B.4: a package defined at run time is the application's): the package aPackageName names joins my names when the registry holds it and it is the application's — one the host named (project), or one that is no package the image was built with —, at their end; nothing for a package of the kernel's root, one the registry does not hold, a name I hold already, or without a project."
	| name |
	application isNil ifTrue: [ ^ self ].
	name := aPackageName asSymbol.
	(applicationNames includes: name) ifTrue: [ ^ self ].
	((projectNames includes: name) or: [ (self isBootPackage: name) not ]) ifFalse: [ ^ self ].
	(PackageManager includesPackage: name) ifFalse: [ ^ self ].
	self application: (application copyWith: name)
]

{ #category : #'application packages' }
SourcesWriter >> forgetApplicationPackage: aPackageName [
	"Under a project (slice WS-K42): the package aPackageName names leaves my names once the registry no longer holds it — after its removal —; nothing while it holds it, or without a project."
	| name |
	application isNil ifTrue: [ ^ self ].
	name := aPackageName asSymbol.
	(applicationNames includes: name) ifFalse: [ ^ self ].
	(PackageManager includesPackage: name) ifTrue: [ ^ self ].
	self application: (application reject: [ :each | each == name ]) asArray
]

{ #category : #'application packages' }
SourcesWriter >> isBootPackage: aSymbol [
	"Whether aSymbol names a package the image was built with (Smalltalk packages, the records of the manifests)."
	^ renderer isBuiltPackage: aSymbol
]

{ #category : #requests }
SourcesWriter >> mayWrite: aPackageName [
	"Whether I write the files of aPackageName: always without a project; under one (ADR-035 B.5) when it is an application package — one the host named, or one defined at run time, which is no package the image was built with (Smalltalk packages) — and never a package of the kernel's root."
	| name |
	application isNil ifTrue: [ ^ true ].
	name := aPackageName asSymbol.
	((applicationNames includes: name) or: [ projectNames includes: name ]) ifTrue: [ ^ true ].
	^ (self isBootPackage: name) not
]

{ #category : #requests }
SourcesWriter >> syncMethod: aSelector side: aSide className: aClassName categories: someCategories [
	"After a save or a removal of aClassName's method aSelector on aSide (#instance or #class): make that method's chunk in the class's files what the image holds now — replaced, added or removed —, someCategories being the extension categories (*Package) the class's methods had before the change. What could not be written before goes along (owed). Answers a read-only { written. warnings }."
	({ aSelector. aSide. aClassName. someCategories } allSatisfy: [ :each | self isPlain: each ]) ifFalse: [ ^ self notPlainAnswer ].
	^ self withOwed: (self sync: aClassName categories: someCategories only: { aSide asSymbol. aSelector asSymbol } header: false)
]

{ #category : #requests }
SourcesWriter >> syncClass: aClassName categories: someCategories [
	"The hook of slice WS-E8.2 after a class definition, a header change or a new version: make the class's files what the image holds — the header rendered from the image, every method's chunk replaced, added or removed —, someCategories as for syncMethod:side:className:categories:. Answers a read-only { written. warnings }."
	((self isPlain: aClassName) and: [ self isPlain: someCategories ]) ifFalse: [ ^ self notPlainAnswer ].
	^ self withOwed: (self sync: aClassName categories: someCategories only: nil header: true)
]

{ #category : #requests }
SourcesWriter >> syncPackage: aPackageName [
	"The hook of slice WS-E8.2 after a package definition — since slice WS-K42 also a redefinition —: writePackage:, and what could not be written before (owed). Answers a read-only { written. warnings }."
	(aPackageName ~~ nil and: [ self isPlain: aPackageName ]) ifFalse: [ ^ self notPlainAnswer ].
	^ self withOwed: (self writePackage: aPackageName)
]

{ #category : #requests }
SourcesWriter >> writePackage: aPackageName [
	"Write <Package>/package.st from PackageManager's record of the package, which under a project joins the application's names first (noteApplicationPackage:). Before it those of the packages that it requires, where an evaluation has defined them and there is none (writePackageFileOf:written:warnings:): without them no build would take this one. Answers a read-only { written. warnings }. ADR-035 B.5."
	| record path written warnings missing isNew lying |
	record := PackageManager packageNamed: aPackageName asSymbol.
	record isNil ifTrue: [ ^ self answerWritten: #() warnings: { 'no source file for the package ', aPackageName asString, ': PackageManager knows no such package' } ].
	self noteApplicationPackage: aPackageName.
	(self mayWrite: aPackageName) ifFalse: [ ^ self answerWritten: #() warnings: { aPackageName asString, '/package.st was not written: ', aPackageName asString, ' is a package of the kernel, whose files a project never writes' } ].
	owedPackages add: aPackageName asSymbol.
	path := aPackageName asString, '/package.st'.
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	record requires do: [ :each | self writePackageFileOf: each written: written warnings: warnings ].
	missing := record requires select: [ :each | self lacksPackageFile: each ].
	missing isEmpty ifFalse: [
		warnings add: path, ' was not written: the package requires ', (missing inject: '' into: [ :all :each | all isEmpty ifTrue: [ each asString ] ifFalse: [ all, ', ', each asString ] ]), ', and with no package.st of ', (missing size = 1 ifTrue: [ 'that one' ] ifFalse: [ 'those' ]), ' no build would take the project'.
		^ self answerWritten: written asArray warnings: warnings asArray ].
	isNew := self lacksPackageFile: aPackageName.
	lying := isNew ifTrue: [ self filesNotReadIn: aPackageName asString ] ifFalse: [ #() ].
	isNew ifTrue: [ | keeping |
		keeping := (self whatKeepsBack: aPackageName asString), (self whatIsTwiceWith: lying of: aPackageName asString).
		keeping isEmpty ifFalse: [ ^ self answerWritten: written asArray warnings: warnings asArray, (keeping collect: [ :each | path, ' was not written. ', each ]) ] ].
	(self write: (self text: (self tonelOfPackage: record) withLineEnds: (self lineEndOf: (self read: path))) to: path)
		ifTrue: [
			owedPackages remove: aPackageName asSymbol.
			isNew ifTrue: [ newPackages add: aPackageName asString ].
			written add: path.
			lying isEmpty ifFalse: [
				warnings add: (self sayThatLay: lying in: aPackageName asString).
				"From now on they differ, and a method that goes elsewhere is looked for in them too (filesOfAll:)."
				self look: lying asArray ].
			(self packageInCapitalsOf: aPackageName asString) ifNotNil: [ :other |
				warnings add: aPackageName asString, ' and ', other, ' differ in capitals alone. On a Mac and on Windows their folders are one, and this project can''t be opened there. Give one of the two packages another name' ] ]
		ifFalse: [ warnings add: (self notWritten: path) ].
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #requests }
SourcesWriter >> packageInFolder: aFolderName [
	"The name that the package.st in the folder aFolderName gives its package, a String, or nil where there is none that reads."
	| bytes parts |
	(aFolderName ~~ nil and: [ self isPlain: aFolderName ]) ifFalse: [ ^ nil ].
	bytes := self read: aFolderName asString, '/package.st'.
	bytes isNil ifTrue: [ ^ nil ].
	parts := self class partsOfPackageText: (bytes decodeUtf8From: (self bomSizeOf: bytes) + 1 to: bytes size).
	^ parts isArray ifTrue: [ (parts at: 1) asString ] ifFalse: [ nil ]
]

{ #category : #requests }
SourcesWriter >> headerExtrasOfClassNamed: aClassName [
	"What the class's file declares and the image cannot answer, for code.export under --sources-dir (ToolSession >> headerExtrasOf:): a read-only { type. exportDescriber } of its header — Symbols or nil (headerExtrasOf:) —, both nil without a readable file."
	| class bytes headerEnd extras |
	(aClassName ~~ nil and: [ self isPlain: aClassName ]) ifFalse: [ ^ { nil. nil } asReadOnlyCopy ].
	class := self boundClassNamed: aClassName.
	(class == nil or: [ (Behavior packageOf: class) isNil ]) ifTrue: [ ^ { nil. nil } asReadOnlyCopy ].
	bytes := self read: (Behavior packageOf: class) asString, '/', (Behavior nameOf: class) asString, '.class.st'.
	bytes isNil ifTrue: [ ^ { nil. nil } asReadOnlyCopy ].
	headerEnd := self headerEndOf: bytes.
	headerEnd isNil ifTrue: [ ^ { nil. nil } asReadOnlyCopy ].
	extras := self headerExtrasOf: (bytes decodeUtf8From: (self bomSizeOf: bytes) + 1 to: headerEnd).
	^ { extras at: 'type' ifAbsent: [ nil ]. extras at: 'exportDescriber' ifAbsent: [ nil ] } asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> snapshotUnit: aUnit [
	"Unit aUnit's snapshot of the sources root (ADR-035 J.3; slice WS-RJ1), taken in my turn, so that it never sees half a change: my turns are the one writer of the files. Answers the snapshot's JSON text — { unit, manifest, files, bytes, stored } — through the host's sourcesSnapshot (SystemJournal snapshot:, or the tests' file access when it answers snapshot:), or a read-only { #failed. why } when the host refused."
	(SystemChange classOf: aUnit) == SmallInteger ifFalse: [ ^ { #failed. 'a unit is an Integer' } asReadOnlyCopy ].
	^ [ (files respondsTo: #snapshot:)
			ifTrue: [ files snapshot: aUnit ]
			ifFalse: [ SystemJournal snapshot: aUnit ] ]
		on: Error
		do: [ :error | error return: { #failed. error messageText asString } asReadOnlyCopy ]
]

{ #category : #requests }
SourcesWriter >> classRemoved: aClassName package: aPackageName [
	"The hook of slice WS-E8.2 after a class removal: fileWrite replaces files and deletes none, so the answer's warnings name the files to delete by hand, those with its methods in other packages too: no build takes an extension of a class that there is not. Nothing is owed to them any more."
	| extensions |
	((self isPlain: aClassName) and: [ self isPlain: aPackageName ]) ifFalse: [ ^ self notPlainAnswer ].
	(self boundClassNamed: aClassName) == nil ifTrue: [ owed removeKey: aClassName asSymbol ifAbsent: [ nil ] ].
	extensions := (((PackageManager packageNames select: [ :each | self mayWrite: each ]) collect: [ :each | each asString, '/', aClassName asString, '.extension.st' ]) select: [ :path | (self read: path) notNil ]) asArray sorted.
	^ self answerWritten: #() warnings: ({ aPackageName asString, '/', aClassName asString, '.class.st' }, extensions collect: [ :path | path, ' was not deleted: remove it by hand (the sources writer replaces files and deletes none)' ])
]

{ #category : #requests }
SourcesWriter >> packageRemoved: aPackageName [
	"The hook of slice WS-E8.2 after a package removal: the answer's warning names the directory to delete by hand. Since slice WS-K42 the package leaves the application's names (forgetApplicationPackage:)."
	(self isPlain: aPackageName) ifFalse: [ ^ self notPlainAnswer ].
	self forgetApplicationPackage: aPackageName.
	^ self answerWritten: #() warnings: { aPackageName asString, '/ was not deleted: remove the package directory by hand (the sources writer replaces files and deletes none)' }
]

{ #category : #syncing }
SourcesWriter >> sync: aClassName categories: someCategories only: aKeyOrNil header: aBoolean [
	"sync:packages:only:header: for the chunk aKeyOrNil ({ side. selector }) names, or every one, and the files of the packages that someCategories name."
	^ self sync: aClassName packages: (self packagesOfCategories: someCategories) only: (aKeyOrNil isNil ifTrue: [ nil ] ifFalse: [ { aKeyOrNil } ]) header: aBoolean
]

{ #category : #syncing }
SourcesWriter >> sync: aClassName packages: morePackages only: moreKeysOrNil header: aHeaderToo [
	"Update every file of aClassName — its class file and the extension files of morePackages and of those its methods name now —, only the chunks that moreKeysOrNil ({ side. selector } each) name or every chunk, the header too when aHeaderToo; and with them whatever these files lack from before (owed). Answers a read-only { written. warnings }.

	Before a method goes into a file that has not got it, the writer looks where it is now, in all files of the class that there are and not only in those that the categories name (formerFilesOf:for:only:from:): by hand, by an evaluation or by another package a category can come to name another file than the one that has the method. A method that changes its file is written into the new one first, and only once it is there taken out of the old one: if the new one can't be written, or the process ends between the two, the method is in a file all the same. If the old one can't be written, the new one doesn't get the method (hold:for:of:only:in:). What can't be written is owed: the next save of whatever class writes it, or says it again. All of it is owed from the start, until every file has been seen to have it."
	| class written warnings places unwritten debt somePackages someKeysOrNil aBoolean gone saved former held keys plan |
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	foreign := nil.
	class := self boundClassNamed: aClassName.
	class == nil ifTrue: [
		owed removeKey: aClassName asSymbol ifAbsent: [ nil ].
		^ self answerWritten: #() warnings: { 'no source file was written: no class named ', aClassName asString } ].
	"For single methods the packages of before say no more than that a move from there was asked for: they are all that extend the class, 2,000 perhaps. A class that only an evaluation has defined gets its first file, which has all its own methods, and so those go along that it has in extension files: without them it is another class after the next start."
	keys := (self lacksClassFile: class) ifTrue: [ nil ] ifFalse: [ moreKeysOrNil ].
	debt := self owe: keys in: (keys isNil ifTrue: [ morePackages ] ifFalse: [ #() ]) of: aClassName.
	saved := debt at: 1.
	somePackages := debt at: 2.
	aBoolean := aHeaderToo or: [ saved isNil ].
	plan := self planFor: class saved: saved packages: somePackages from: morePackages in: warnings.
	places := plan at: 1.
	former := plan at: 2.
	someKeysOrNil := plan at: 3.
	held := plan at: 4.
	places do: [ :each | (held includes: each) ifFalse: [ self write: each only: someKeysOrNil header: (aBoolean and: [ each isClassFile ]) moving: nil written: written warnings: warnings ] ].
	"The second time over all that the file lacks, and not only what leaves it: what it says then that it lacks is all."
	gone := places collect: [ :each | each staying select: [ :key | places anySatisfy: [ :other | other holds: key ] ] ].
	1 to: places size do: [ :index | | each |
		each := places at: index.
		(gone at: index) isEmpty ifFalse: [ self write: each only: someKeysOrNil header: (aBoolean and: [ each isClassFile ]) moving: (gone at: index) written: written warnings: warnings ].
		each staying do: [ :key |
			self say: (self nameOf: key in: class), ' stays in ', each path, ' as it was, ', ((places anySatisfy: [ :other | other owns: key ])
				ifTrue: [ 'until its new file is written' ]
				ifFalse: [ 'for no file of its new category is written' ]) in: warnings ] ].
	self say: former of: class wentAmong: places askedFor: saved from: morePackages in: warnings.
	self warnOfMethodsInNoFile: class only: someKeysOrNil but: (places inject: #() into: [ :all :each | all, each staying ]) in: warnings.
	unwritten := places select: [ :each | each isUnfinished ].
	unwritten isEmpty ifTrue: [ owed removeKey: aClassName asSymbol ] ifFalse: [
		owed at: aClassName asSymbol put: {
			(someKeysOrNil isNil or: [ unwritten anySatisfy: [ :each | each missed isNil ] ]) ifTrue: [ nil ] ifFalse: [ (unwritten inject: #() into: [ :all :each | all, each missed, each staying ]) asSet asArray ].
			(places collect: [ :each | each package ]) asSet asArray } ].
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #syncing }
SourcesWriter >> owe: someKeysOrNil in: somePackages of: aClassName [
	"Add to what the files of aClassName lack, in the files of somePackages too: the chunks that someKeysOrNil name, or nil for every one and the header. Answers all of it, { keys or nil. packages }."
	| before debt |
	before := owed at: aClassName asSymbol ifAbsent: [ { #(). #() } ].
	debt := {
		(someKeysOrNil isNil or: [ (before at: 1) isNil ]) ifTrue: [ nil ] ifFalse: [ ((before at: 1) asArray, someKeysOrNil asArray) asSet asArray ].
		((before at: 2) asArray, (somePackages asArray collect: [ :each | each asString ])) asSet asArray }.
	owed at: aClassName asSymbol put: debt.
	^ debt
]

{ #category : #syncing }
SourcesWriter >> isFileOf: aClass bytes: bytes [
	"Whether the class that a file's header names is aClass: the file of Order is there under the name ORDER too where the disk doesn't tell capitals apart."
	| name end definition |
	name := (Behavior nameOf: aClass) asString.
	end := self headerEndOf: bytes.
	end isNil ifTrue: [ ^ true ].
	definition := [ ClassDefinitionReader read: (bytes decodeUtf8From: (self bomSizeOf: bytes) + 1 to: end) ] on: Error do: [ :error | error return: nil ].
	^ definition isNil or: [ definition name isNil or: [ definition name asString = name or: [ (definition name asString sameAs: name) not ] ] ]
]

{ #category : #syncing }
SourcesWriter >> textOfForeignFile: aPath bytes: bytes [
	"That aPath was not written since it is the file of another class, whose name differs in capitals alone."
	| other |
	other := (ClassDefinitionReader read: (bytes decodeUtf8From: (self bomSizeOf: bytes) + 1 to: (self headerEndOf: bytes))) name asString.
	^ aPath, ' was not written, the image alone has the change: it is the file of ', other, ' here. The two names differ in capitals alone, and on a Mac and on Windows that is one file. Give the new class another name'
]

{ #category : #syncing }
SourcesWriter >> packageInCapitalsOf: aPackageName [
	"The package whose name differs from aPackageName in capitals alone, a String, or nil."
	^ (PackageManager packageNames detect: [ :each | each asString ~= aPackageName and: [ each asString sameAs: aPackageName ] ] ifNone: [ nil ]) ifNotNil: [ :name | name asString ]
]

{ #category : #syncing }
SourcesWriter >> warnOfCapitalsOf: aPath in: warnings [
	"aPath is a new file. Where the folder has one whose name differs in capitals alone, on a disk that tells them apart, the project can't be opened on others."
	| answer |
	answer := self answerTo: { '*/', (aPath copyFrom: (aPath indexOf: $/) + 1 to: aPath size) } asReadOnlyCopy texts: false.
	answer isNil ifTrue: [ ^ self ].
	((answer at: 'there' ifAbsent: [ #() ]) select: [ :each | each ~= aPath and: [ each sameAs: aPath ] ]) do: [ :each |
		self say: aPath, ' and ', each, ' differ in capitals alone. On a Mac and on Windows they are one file, and this project can''t be opened there. Give one of the two classes another name' in: warnings ]
]

{ #category : #syncing }
SourcesWriter >> planFor: class saved: saved packages: somePackages from: morePackages in: warnings [
	"What a save of the chunks that saved names, or of every one with nil, comes to, { the files that it is written to, a ClassFileUpdate each. those that lose a method (formerFilesOf:for:only:from:). the chunks that change with it. those of the files that have to wait (hold:for:of:only:in:) }. Nothing is written but each old file as it is."
	| own places former someKeysOrNil |
	own := Behavior packageOf: class.
	places := OrderedCollection new.
	(own notNil and: [ PackageManager includesPackage: own ])
		ifTrue: [
			"Under a project a kernel class's own file is never written (ADR-035 B.5): the session refused every change of it, so only an extension of the application's brought me here."
			(self mayWrite: own) ifTrue: [ places add: (ClassFileUpdate of: class kind: #class package: own asString) ] ]
		ifFalse: [ warnings add: (Behavior nameOf: class) asString, ' belongs to no package PackageManager knows: no source file was written for it' ].
	"own among them: a class moved into the package that had extended it has methods under that star, in its extension file. Where a few methods are saved it is only their packages: Object may have extensions in 2,000, and formerFilesOf:for:only:from: finds a method elsewhere."
	((somePackages asArray, (self packagesOfCategories: (saved isNil ifTrue: [ self extensionCategoriesOf: class ] ifFalse: [ self categoriesOf: saved in: class ]))) asSet asArray
		select: [ :each | (self mayWrite: each) and: [ PackageManager includesPackage: each asSymbol ] ])
		sorted do: [ :package | places add: (ClassFileUpdate of: class kind: #extension package: package) ].
	former := self formerFilesOf: class for: places only: saved from: morePackages.
	former do: [ :each | (places includes: (each at: 1)) ifFalse: [ places add: (each at: 1) ] ].
	someKeysOrNil := saved isNil ifTrue: [ nil ] ifFalse: [ (former inject: saved into: [ :all :each | all, (each at: 2) ]) asSet asArray ].
	^ { places. former. someKeysOrNil. self hold: places for: former of: class only: someKeysOrNil in: warnings }
]

{ #category : #syncing }
SourcesWriter >> formerFilesOf: aClass for: places only: someKeysOrNil from: somePackages [
	"The files that lose a method with this save, { the ClassFileUpdate. the keys. whether it was among places } each. A method goes into a file that has not got it when someKeysOrNil name it, or for nil, or where the place has no file yet and is written whole; and one that was removed may be elsewhere than its category says. For these, and only then, each other file of the class is looked at (filesOf:), whatever package it is of. Not the class file of another package, which the class left when it moved: it is deleted by hand, and the move said so. Nor a file in a folder without package.st, which no build reads."
	| wanted there moving own found |
	wanted := self setOf: someKeysOrNil.
	there := Set new.
	moving := Set new.
	places do: [ :place | | bytes present methods |
		bytes := self bytesAt: place path of: aClass.
		place bytes: bytes.
		"What lies in a folder without a package.st is nowhere for a build."
		present := self keysOfChunks: (bytes isNil ifTrue: [ nil ] ifFalse: [ (self lacksPackageFile: place package) ifTrue: [ nil ] ifFalse: [ bytes ] ]).
		there addAll: present.
		methods := (self methodsOf: aClass kind: place kind package: place package) collect: [ :each | self keyOf: each ].
		place keys: methods.
		(wanted isNil or: [ bytes notNil or: [ methods anySatisfy: [ :key | wanted includes: key ] ] ]) ifTrue: [
			methods do: [ :key |
				((present includes: key) not and: [ wanted isNil or: [ bytes isNil or: [ wanted includes: key ] ] ]) ifTrue: [ moving add: key ] ] ] ].
	wanted isNil ifFalse: [ wanted do: [ :key |
		((there includes: key) or: [ (self methodNamed: key in: aClass) notNil ]) ifFalse: [ moving add: key ] ] ].
	moving isEmpty ifTrue: [ ^ #() ].
	own := places asArray.
	found := OrderedCollection new.
	(self filesOf: aClass) do: [ :path | | mine var update keys |
		mine := own detect: [ :each | each path = path ] ifNone: [ nil ].
		keys := (self keysOfChunks: (mine isNil ifTrue: [ self bytesAt: path of: aClass ] ifFalse: [ self bytesOf: mine ])) select: [ :key | moving includes: key ].
		keys isEmpty ifFalse: [
			update := mine ifNil: [ self extensionFileAt: path of: aClass from: somePackages ].
			update isNil ifFalse: [ | leaving |
				leaving := (keys select: [ :key | (update owns: key) not ]) asArray.
				leaving isEmpty ifFalse: [ found add: { update. leaving. mine notNil } ] ] ] ].
	^ found asArray
]

{ #category : #syncing }
SourcesWriter >> categoriesOf: someKeys in: aClass [
	"The extension categories of those methods of someKeys that aClass has."
	^ ((someKeys collect: [ :key | self methodNamed: key in: aClass ]) select: [ :method | method notNil and: [ renderer isExtensionCategory: method category ] ])
		collect: [ :method | method category ]
]

{ #category : #syncing }
SourcesWriter >> extensionFileAt: aPath of: aClass from: somePackages [
	"The ClassFileUpdate of the extension file aPath of aClass in the folder of whatever package, or nil for a class file and for a folder that no build reads, but for those of somePackages, where the tools have written it."
	| folder update |
	folder := aPath copyFrom: 1 to: (aPath indexOf: $/) - 1.
	((aPath endsWith: '.extension.st') and: [ (somePackages includes: folder) or: [ (foreign notNil and: [ foreign includesKey: aPath ]) or: [ (self read: folder, '/package.st') notNil ] ] ]) ifFalse: [ ^ nil ].
	update := ClassFileUpdate of: aClass kind: #extension package: folder.
	update keys: ((self methodsOf: aClass kind: #extension package: folder) collect: [ :each | self keyOf: each ]).
	^ update
]

{ #category : #syncing }
SourcesWriter >> filesOf: aClass [
	"The paths of the files of aClass under the directory, in the folder of whatever package, in order (filesOfAll:)."
	| name |
	name := (Behavior nameOf: aClass) asString.
	^ (self filesOfAll: { name }) at: name
]

{ #category : #syncing }
SourcesWriter >> filesOfAll: someClassNames [
	"The name of each class -> the paths of its files under the directory, in the folder of whatever package, in order. The host has them in memory, as they were last read or written (sourcesDiverged, the folder *), and a poll has found those that somebody put there since. Where no host answers, each package's folder is looked into. And those which a build reads and I can't (foreign), with their bytes: in a folder that is a link, or whose name the tools don't write. Ask for many at once: the host goes over all files each time."
	| names answer paths files |
	files := Dictionary new.
	names := Dictionary new.
	someClassNames do: [ :each |
		files at: each put: OrderedCollection new.
		names at: each, '.class.st' put: each; at: each, '.extension.st' put: each ].
	answer := self answerTo: (names keys asArray collect: [ :each | '*/', each ]) asReadOnlyCopy texts: false.
	paths := Set new.
	foreign := Dictionary new.
	answer isNil ifFalse: [ (answer at: 'foreign' ifAbsent: [ #() ]) do: [ :each | foreign at: (each at: 'path') put: (each at: 'text') utf8Encoded ] ].
	paths addAll: foreign keys.
	(answer notNil and: [ answer includesKey: 'there' ])
		ifTrue: [
			paths addAll: (answer at: 'there').
			diverged keysDo: [ :path | paths add: path ] ]
		ifFalse: [ someClassNames do: [ :name | (self pathsOfTarget: { #class. name }) do: [ :path | (self read: path) isNil ifFalse: [ paths add: path ] ] ] ].
	paths do: [ :path |
		(names at: (path copyFrom: (path indexOf: $/) + 1 to: path size) ifAbsent: [ nil ]) ifNotNil: [ :name | (files at: name) add: path ] ].
	files keys asArray do: [ :name | files at: name put: (files at: name) asArray sorted ].
	^ files
]

{ #category : #syncing }
SourcesWriter >> hold: places for: formerFiles of: aClass only: someKeysOrNil in: warnings [
	"Those of places that are not written now: those that a folder keeps back (holdWhatAFolderNames:of:only:in:), and more. A file that loses a method (formerFilesOf:for:only:from:) has to take a write first, of what it has: where it can't, read-only or edited by hand meanwhile, the file that gets the method waits, for else the method would be in two files and no build would take the project. And what waits loses nothing, so that the files wait which get a method from it. What they lack is owed, and warnings says which file it is that could not be written."
	| held var found wanted gets removed |
	held := (self holdWhatAFolderNames: places of: aClass only: someKeysOrNil in: warnings) asOrderedCollection.
	wanted := self setOf: someKeysOrNil.
	(formerFiles reject: [ :former | held includes: (former at: 1) ]) do: [ :former | | old bytes |
		old := former at: 1.
		bytes := self bytesOf: old.
		(self write: (bytes decodeUtf8From: 1 to: bytes size) to: old path) ifFalse: [
			self say: (self notWritten: old path) in: warnings.
			held add: old ] ].
	held isEmpty ifTrue: [ ^ held ].
	gets := [ :place :former | place ~~ (former at: 1) and: [ (former at: 2) anySatisfy: [ :key | place owns: key ] ] ].
	found := true.
	[ found ] whileTrue: [
		found := false.
		formerFiles do: [ :former | (held includes: (former at: 1)) ifTrue: [
			places do: [ :place | ((held includes: place) not and: [ gets value: place value: former ]) ifTrue: [ held add: place. found := true ] ] ] ] ].
	"One that was removed belongs to no file, and a file that waits has it still: it is owed there."
	removed := wanted isNil ifTrue: [ #() ] ifFalse: [ wanted asArray select: [ :key | (self methodNamed: key in: aClass) isNil ] ].
	held do: [ :place | | there |
		there := removed isEmpty ifTrue: [ #() ] ifFalse: [ self keysOfChunks: (self bytesOf: place) ].
		place missed: (wanted isNil ifTrue: [ nil ] ifFalse: [ (wanted asArray select: [ :key | place owns: key ]), (removed select: [ :key | there includes: key ]) ]) ].
	formerFiles do: [ :former | | old |
		old := former at: 1.
		(held includes: old) ifTrue: [
			old staying: ((former at: 2) select: [ :key | places anySatisfy: [ :place | place ~~ old and: [ place owns: key ] ] ]).
			old missed isNil ifFalse: [ old missed: (old missed, ((former at: 2) reject: [ :key | old staying includes: key ])) asSet asArray ] ] ].
	^ held
]

{ #category : #syncing }
SourcesWriter >> say: formerFiles of: aClass wentAmong: places askedFor: someKeysOrNil from: somePackages in: warnings [
	"Which methods of formerFiles went with the save though nobody had asked for it: all but those of someKeysOrNil, or nil for all, whose category named the old file before, one of places or of somePackages. One that is not in its new file, or still in its old one, has its own sentence."
	| asked |
	asked := self setOf: someKeysOrNil.
	formerFiles do: [ :former | | old silent |
		old := former at: 1.
		silent := ((former at: 3) or: [ somePackages includes: old package ]) ifTrue: [ asked ifNil: [ (former at: 2) asSet ] ] ifFalse: [ Set new ].
		places do: [ :place | | keys |
			keys := (former at: 2) select: [ :key | (silent includes: key) not and: [ (place holds: key) and: [ (old staying includes: key) not and: [ (old misses: key) not ] ] ] ].
			keys isEmpty ifFalse: [
				self say: (self namesOf: keys in: aClass), ' went with this save from ', old path, ' to ', place path, (keys size = 1 ifTrue: [ ', where its category puts it' ] ifFalse: [ ', where their categories put them' ]) in: warnings ] ] ]
]

{ #category : #syncing }
SourcesWriter >> methodNamed: aKey in: aClass [
	"The method of aClass that aKey names, or nil."
	^ Behavior methodOf: ((aKey at: 1) == #class ifTrue: [ Behavior classOf: aClass ] ifFalse: [ aClass ]) at: (aKey at: 2)
]

{ #category : #syncing }
SourcesWriter >> bytesAt: aPath of: aClass [
	"The bytes of the file aPath of aClass, also where I can't read it myself (foreign), or nil."
	^ (self read: aPath) ifNil: [
		foreign isNil ifTrue: [ self filesOf: aClass ].
		foreign at: aPath ifAbsent: [ nil ] ]
]

{ #category : #syncing }
SourcesWriter >> bytesOf: anUpdate [
	"The bytes of anUpdate's file, read once until it is written."
	anUpdate bytes isNil ifTrue: [ anUpdate bytes: (self bytesAt: anUpdate path of: anUpdate subject) ].
	^ anUpdate bytes
]

{ #category : #syncing }
SourcesWriter >> namesOf: someKeys in: aClass [
	"The names of a few of the methods, and how many more there are."
	| names |
	names := (someKeys collect: [ :key | self nameOf: key in: aClass ]) asArray sorted.
	^ ((names copyFrom: 1 to: (names size min: 5)) inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ', ', each ] ]),
		(names size > 5 ifTrue: [ ' and ', (names size - 5) printString, ' more' ] ifFalse: [ '' ])
]

{ #category : #syncing }
SourcesWriter >> keysOfChunks: bytesOrNil [
	"The keys of the methods in a file's bytes, a Set; empty where there is none, or none that reads."
	| split |
	bytesOrNil isNil ifTrue: [ ^ Set new ].
	split := self chunksOf: bytesOrNil.
	^ split isNil ifTrue: [ Set new ] ifFalse: [ ((split at: 2) collect: [ :chunk | { chunk at: 4. chunk at: 5 } ]) asSet ]
]

{ #category : #syncing }
SourcesWriter >> say: aText in: warnings [
	"Add the sentence aText to warnings, unless it is there: a file may be tried twice."
	(warnings includes: aText) ifFalse: [ warnings add: aText ]
]

{ #category : #syncing }
SourcesWriter >> nameOf: aKey in: aClass [
	^ (Behavior nameOf: ((aKey at: 1) == #class ifTrue: [ Behavior classOf: aClass ] ifFalse: [ aClass ])) asString, ' >> ', (aKey at: 2) asString
]

{ #category : #syncing }
SourcesWriter >> withOwed: anAnswer [
	"anAnswer to a save, with what goes along to a new package (takeWhatNewPackagesHave), and with what the files of other classes and packages still lack since an earlier write failed: written now, or said again."
	| report written warnings |
	(owed isEmpty and: [ owedPackages isEmpty and: [ newPackages isEmpty ] ]) ifTrue: [ ^ anAnswer ].
	written := (anAnswer at: 1) asOrderedCollection.
	warnings := (anAnswer at: 2) asOrderedCollection.
	self add: self takeWhatNewPackagesHave to: written and: warnings.
	report := self writeOwed.
	self
		add: { report at: 1. ((report at: 2) reject: [ :each | warnings includes: each ]) collect: [ :each | 'From a save before this one: ', each ] }
		to: written
		and: warnings.
	"What waited at first, and is written now that the rest is."
	^ self
		answerWritten: written asArray
		warnings: (warnings reject: [ :each | written anySatisfy: [ :path | (each beginsWith: path, ' was not written') and: [ (owed isEmpty and: [ owedPackages isEmpty ]) ] ] ]) asArray
]

{ #category : #requests }
SourcesWriter >> writeOwed [
	"Write what an earlier save could not, as far as it goes now. Answers a read-only { written. warnings }, a sentence for each file that is still missing something."
	| written warnings |
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	owedPackages asArray sorted do: [ :each |
		(PackageManager packageNamed: each) isNil
			ifTrue: [ owedPackages remove: each ]
			ifFalse: [ self add: (self answerOf: [ self writePackage: each ] for: 'the package ', each) to: written and: warnings ] ].
	owed keys sorted do: [ :each | self add: (self writeOwedOf: each) to: written and: warnings ].
	self add: self takeWhatNewPackagesHave to: written and: warnings.
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #syncing }
SourcesWriter >> takeWhatNewPackagesHave [
	"A program has defined Shop-Core while Shop had methods in `*Shop-Core-x`. A category names the longest name of a package that there is, so they are Shop-Core's, and no build takes them from Shop's folder once Shop-Core has its package.st, which it has got now. They are owed to its files from here on, and go there as any method that changes its file (formerFilesOf:for:only:from:). Answers a read-only { written. warnings }."
	| written warnings |
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	[ newPackages isEmpty ] whileFalse: [ | name methods |
		name := newPackages asArray sorted at: 1.
		newPackages remove: name.
		methods := self methodsInFormerFilesOf: name.
		(methods collect: [ :each | each at: 2 ]) asSet asArray sorted do: [ :class |
			self owe: ((methods select: [ :each | (each at: 2) = class ]) inject: #() into: [ :all :each | all, (each at: 3) ]) in: { name } of: class.
			self add: (self writeOwedOf: class) to: written and: warnings ] ].
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #syncing }
SourcesWriter >> methodsInFormerFilesOf: aPackageName [
	"{ the file. the class's name. the keys of the methods. those of them that the image has not got there } for each file of another package with methods whose category names aPackageName, a package that there was not when they were saved: one whose name aPackageName begins with, up to a hyphen, had them. The files are asked and not the image: what an evaluation has removed or changed is still in them, and no build takes it from there."
	| known former found |
	former := (((1 to: aPackageName size) select: [ :index | index > 1 and: [ (aPackageName at: index) = $- ] ]) collect: [ :index | aPackageName copyFrom: 1 to: index - 1 ])
		select: [ :each | (self mayWrite: each) and: [ (self read: each, '/package.st') notNil ] ].
	known := [ :name | name asString = aPackageName or: [ (self read: name asString, '/package.st') notNil ] ].
	found := OrderedCollection new.
	former do: [ :folder | (self filesIn: folder) do: [ :path | | bytes var name var keys |
		bytes := self read: path.
		(bytes notNil and: [ self bytes: bytes include: '*', aPackageName ]) ifTrue: [
			name := (path copyFrom: folder size + 2 to: (path indexOf: $.) - 1) asSymbol.
			keys := ((self chunksOf: bytes) ifNil: [ { 0. #() } ]) at: 2.
			keys := (keys select: [ :chunk | (Package nameInCategory: (self categoryOfChunk: chunk of: bytes) known: known) = aPackageName asSymbol ]) collect: [ :chunk | { chunk at: 4. chunk at: 5 } ].
			keys isEmpty ifFalse: [ found add: { path. name. keys asArray. (keys reject: [ :key | self has: key of: name in: aPackageName ]) asArray } ] ] ] ].
	^ found asArray
]

{ #category : #syncing }
SourcesWriter >> has: aKey of: aClassName in: aPackageName [
	"Whether the image has the method, in a category that names aPackageName."
	| class method |
	class := self boundClassNamed: aClassName.
	class == nil ifTrue: [ ^ false ].
	method := self methodNamed: aKey in: class.
	^ method notNil and: [ (PackageManager packageOfCategory: method category) = aPackageName asSymbol ]
]

{ #category : #syncing }
SourcesWriter >> filesIn: aFolderName [
	"The paths of the class and extension files in the folder aFolderName, in order, as the host has them in memory (filesOf:); none where no host answers."
	| answer |
	answer := self answerTo: { aFolderName, '/*' } asReadOnlyCopy texts: false.
	^ ((answer notNil and: [ answer includesKey: 'there' ])
		ifTrue: [ answer at: 'there' ]
		ifFalse: [ #() ]) reject: [ :path | path endsWith: '/package.st' ]
]

{ #category : #syncing }
SourcesWriter >> bytes: bytes include: aString [
	^ (bytes decodeUtf8From: 1 to: bytes size) includesSubstring: aString
]

{ #category : #syncing }
SourcesWriter >> whatKeepsBack: aPackageName [
	"Why the new package aPackageName can't have its package.st now, an Array of sentences: with it no build would take what other files have under its star (methodsInFormerFilesOf:). They give it up at once, if the whole move of the class can take place (mayGo:of:to:in:), for a file waits with all that it gets; but not a method that an evaluation removed or changed, which is saved in the file alone, nor one that the image has in a package without package.st, for the next build doesn't know that one."
	^ ((self methodsInFormerFilesOf: aPackageName) collect: [ :each | | path said |
		path := each at: 1.
		said := OrderedCollection new.
		(each at: 4) isEmpty
			ifTrue: [
				(self mayGo: (each at: 3) of: (each at: 2) to: aPackageName in: said)
					ifTrue: [ nil ]
					ifFalse: [ 'Methods of ', aPackageName, ' are still in ', path, ' and can not leave it now, and with the package.st of ', aPackageName, ' no build takes them from there. ', (said inject: '' into: [ :all :sentence | all isEmpty ifTrue: [ sentence ] ifFalse: [ all, '. ', sentence ] ]) ] ]
			ifFalse: [ | other |
				other := (each at: 4) inject: nil into: [ :found :key | found ifNil: [ self packageWithoutFileOf: key of: (each at: 2) ] ].
				path, ' has ', (self wordsOf: (each at: 4) in: (each at: 2)), ' under the star of ', aPackageName, ', and with its package.st no build takes that from there. ', (other isNil
					ifTrue: [ 'The image does not have it so, since an evaluation removed or changed it. Save it in the category that it is to have, or take it out of the file, and save again' ]
					ifFalse: [ 'In the image it belongs to ', other, ', which only an evaluation has defined, and which has no package.st yet. Save a method of ', other, ' first: then it goes there' ]) ] ]) reject: [ :each | each isNil ]
]

{ #category : #syncing }
SourcesWriter >> filesNotReadIn: aFolderName [
	"The paths of the class and extension files in the folder aFolderName, if it has no package.st, or for * those in all such folders, in order. No build reads them, so the image has nothing of them, and they are among the files that differ only once the folder has one. None where no host answers."
	| answer |
	answer := self answerTo: { aFolderName, '/*' } asReadOnlyCopy texts: false.
	^ answer isNil ifTrue: [ #() ] ifFalse: [ answer at: 'unread' ifAbsent: [ #() ] ]
]

{ #category : #requests }
SourcesWriter >> filesNotRead [
	"The first fifty files that lie in folders without a package.st (filesNotReadIn:), a read-only Array: image_info names them."
	| files |
	files := self filesNotReadIn: '*'.
	^ (files first: (files size min: 50)) asArray asReadOnlyCopy
]

{ #category : #syncing }
SourcesWriter >> sayThatLay: somePaths in: aPackageName [
	"Said with the package.st that somePaths have been waiting for."
	| some |
	some := somePaths first: (somePaths size min: 5).
	^ 'The folder ', aPackageName, ' had no package.st until now, and there are files in it that the image has not got: ', (some inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ', ', each ] ]), (somePaths size > 5 ifTrue: [ ' and ', (somePaths size - 5) printString, ' more' ] ifFalse: [ '' ]), '. They are new on disk now: take them in, with Load from disk in the browser or adopt_changes, or delete them. The next start reads them'
]

{ #category : #syncing }
SourcesWriter >> whatIsTwiceWith: somePaths of: aPackageName [
	"Why the package.st of aPackageName can't be written over somePaths, files that lie in its folder and that no build has read: a sentence for each class that another file or package has too, for each method that another file has too or that would have to go into one of them, or that the image has in another package, for each extension of a class that there is not, and for the methods whose category names another package. No build would take the project with them."
	| files names known sentences going |
	somePaths isEmpty ifTrue: [ ^ #() ].
	going := self methodsInFormerFilesOf: aPackageName.
	sentences := OrderedCollection new.
	names := (somePaths collect: [ :path | self nameOfClassIn: path ]) asSet asArray sorted.
	files := self filesOfAll: names.
	known := [ :name | name asString = aPackageName or: [ (self read: name asString, '/package.st') notNil ] ].
	names do: [ :name | | class own others |
		class := self boundClassNamed: name.
		own := (somePaths select: [ :path | (self nameOfClassIn: path) = name ]) asArray.
		others := ((files at: name) reject: [ :path | own includes: path ]) asArray.
		own do: [ :path | | chunks bytes |
			bytes := self read: path.
			chunks := (bytes isNil ifTrue: [ nil ] ifFalse: [ self chunksOf: bytes ]) ifNil: [ { 0. #() } ].
			(path endsWith: '.class.st')
				ifTrue: [ | other |
					other := others detect: [ :each | each endsWith: '.class.st' ] ifNone: [ (class == nil or: [ (Behavior packageOf: class) isNil or: [ (Behavior packageOf: class) asString = aPackageName ] ]) ifTrue: [ nil ] ifFalse: [ 'The package ', (Behavior packageOf: class) asString ] ].
					other isNil ifFalse: [ sentences add: path, ' has the class ', name, '. ', other, ' has it too, and no build takes it from two files: delete one of them' ] ]
				ifFalse: [ | foreign elsewhere |
					(class == nil and: [ ((own, others) anySatisfy: [ :each | each endsWith: '.class.st' ]) not ]) ifTrue: [
						sentences add: path, ' has methods of the class ', name, ', and there is none: move it away, or write the class first' ].
					foreign := ((chunks at: 2) select: [ :chunk | (Package nameInCategory: (self categoryOfChunk: chunk of: bytes) known: known) ~= aPackageName asSymbol ]) collect: [ :chunk | { chunk at: 4. chunk at: 5 } ].
					foreign isEmpty ifFalse: [
						sentences add: path, ' has ', (self wordsOf: foreign in: name), ' in a category that does not name ', aPackageName, ', and no build takes that: write `*', aPackageName, '` there, or move it away' ].
					"Also what the image alone has, in another package: its file gets it with the next save."
					elsewhere := class == nil ifTrue: [ #() ] ifFalse: [ ((chunks at: 2) collect: [ :chunk | { chunk at: 4. chunk at: 5 } ]) select: [ :key |
						(self methodNamed: key in: class) notNil and: [ (self has: key of: name in: aPackageName) not and: [ others noneSatisfy: [ :each | (self keysOfChunks: (self bytesForABuildAt: each)) includes: key ] ] ] ] ].
					elsewhere isEmpty ifFalse: [
						sentences add: path, ' has ', (self wordsOf: elsewhere in: name), ', which the image has in another package: delete it there' ] ] ].
		going do: [ :each | | place |
			place := aPackageName, '/', name, '.extension.st'.
			((each at: 2) asString = name and: [ own includes: place ]) ifTrue: [
				sentences add: (self wordsOf: (each at: 3) in: name), ' in ', (each at: 1), ' would go into ', place, ', which the image has not got: move that file away' ] ].
		sentences addAll: (self methodsIn: own and: others of: class named: name) ].
	^ (sentences collect: [ :each | each, '. Then save again' ]) asArray
]

{ #category : #syncing }
SourcesWriter >> methodsIn: somePaths and: otherPaths of: aClassOrNil named: aClassName [
	"A sentence for each two files that have a method both, one of them among somePaths."
	| sentences keys |
	sentences := OrderedCollection new.
	keys := Dictionary new.
	somePaths do: [ :path | keys at: path put: (self keysOfChunks: (self read: path)) ].
	otherPaths do: [ :path | keys at: path put: (self keysOfChunks: (self bytesForABuildAt: path)) ].
	somePaths doWithIndex: [ :path :index | (somePaths copyFrom: index + 1 to: somePaths size), otherPaths do: [ :other | | both |
		both := ((keys at: path) select: [ :key | (keys at: other) includes: key ]) asArray.
		both isEmpty ifFalse: [
			sentences add: (aClassOrNil == nil
				ifTrue: [ (self wordsOf: both in: aClassName), ' is in ', path, ' and in ', other, ', and no build takes that. Delete it in one of them' ]
				ifFalse: [ self sayThat: both of: aClassOrNil areIn: path and: other ]) ] ] ].
	^ sentences asArray
]

{ #category : #syncing }
SourcesWriter >> nameOfClassIn: aPath [
	"Order, of Shop/Order.class.st and of Shop/Order.extension.st."
	^ aPath copyFrom: (aPath indexOf: $/) + 1 to: (aPath indexOf: $.) - 1
]

{ #category : #syncing }
SourcesWriter >> mayGo: someKeys of: aClassName to: aPackageName in: warnings [
	"Whether these methods would go to the file of aPackageName now, with what else the class's files lack. If not, warnings says which file it is that can't be written."
	| debt |
	debt := owed at: aClassName ifAbsent: [ { #(). #() } ].
	^ ((self
		planFor: (self boundClassNamed: aClassName)
		saved: ((debt at: 1) isNil ifTrue: [ nil ] ifFalse: [ ((debt at: 1) asArray, someKeys) asSet asArray ])
		packages: ((debt at: 2) asArray, { aPackageName }) asSet asArray
		from: #()
		in: warnings) at: 4) allSatisfy: [ :place | place package asString ~= aPackageName ]
]

{ #category : #syncing }
SourcesWriter >> packageWithoutFileOf: aKey of: aClassName [
	"The name of the package that the method's category names in the image, if it has no package.st, or nil."
	| class method package |
	class := self boundClassNamed: aClassName.
	method := class == nil ifTrue: [ nil ] ifFalse: [ self methodNamed: aKey in: class ].
	package := method isNil ifTrue: [ nil ] ifFalse: [ PackageManager packageOfCategory: method category ].
	^ (package notNil and: [ (renderer isExtensionCategory: method category) and: [ (self mayWrite: package) and: [ (self read: package asString, '/package.st') isNil ] ] ])
		ifTrue: [ package asString ]
		ifFalse: [ nil ]
]

{ #category : #syncing }
SourcesWriter >> wordsOf: someKeys in: aClassName [
	"'Order >> total, Order class >> new', of a class that the image may not have."
	^ someKeys inject: '' into: [ :all :key |
		(all isEmpty ifTrue: [ '' ] ifFalse: [ all, ', ' ]), aClassName asString, ((key at: 1) == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', (key at: 2) asString ]
]

{ #category : #syncing }
SourcesWriter >> holdWhatAFolderNames: places of: aClass only: someKeysOrNil in: warnings [
	"Those of places that are not written now, since a method that they would get is in a category that names another package for the next build (folderLeftFor:)."
	| wanted |
	wanted := self setOf: someKeysOrNil.
	^ places select: [ :place | | methods var left |
		methods := place isClassFile ifTrue: [ #() ] ifFalse: [
			(self methodsOf: aClass kind: #extension package: place package) select: [ :each | wanted isNil or: [ (self bytesOf: place) isNil or: [ wanted includes: (self keyOf: each) ] ] ] ].
		left := nil.
		(methods collect: [ :each | each category ]) asSet do: [ :category | left isNil ifTrue: [ (self folderLeftFor: category) ifNotNil: [ :name | left := { category. name } ] ] ].
		left isNil ifFalse: [
			self say: place path, ' was not written: `', (left at: 1) asString, '` names ', (left at: 2), ' for the next build, whose folder is there though the image has no such package. Delete the folder ', (left at: 2), ' and save again, or save in another category' in: warnings ].
		left notNil ]
]

{ #category : #syncing }
SourcesWriter >> folderLeftFor: aCategoryOrNil [
	"The package that aCategoryOrNil will name for the next build and does not name in the image, or nil: one that was removed, and whose folder is still there."
	| star named |
	(renderer isExtensionCategory: aCategoryOrNil) ifFalse: [ ^ nil ].
	star := aCategoryOrNil asString copyFrom: 2 to: aCategoryOrNil size.
	named := ((PackageManager packageOfCategory: aCategoryOrNil) ifNil: [ '' ]) asString.
	(star size to: named size + 1 by: -1) do: [ :end |
		(end = star size or: [ (star at: end + 1) = $- ]) ifTrue: [ | name |
			name := star copyFrom: 1 to: end.
			(self packageInFolder: name) = name ifTrue: [ ^ name ] ] ].
	^ nil
]

{ #category : #requests }
SourcesWriter >> writeOwedAtTheEnd [
	"writeOwed for the last time, as the process ends: what is left then is said once, to whoever asks first, the MCP endpoint or the browser's listener."
	| answer targets |
	answer := self writeOwed.
	targets := self owedTargets.
	owed := Dictionary new.
	owedPackages := Set new.
	targets isEmpty ifTrue: [ ^ answer ].
	"The image ends, so what a save's warning says of it holds no longer."
	^ self
		answerWritten: (answer at: 1)
		warnings: { 'The files do not have as the image had it: ', (targets inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ', ', each ] ]),
			'. They stay as they are: a method that was removed or moved is where it was, and what was new or changed is gone with the image. Copy its source from the page''s editor, if it is open there; under mcp and with --mcp it is in the project''s record too, build/journal/journal.jsonl' },
			((answer at: 2) collect: [ :each | each copyReplaceAll: '; the image keeps the change' with: '' ])
]

{ #category : #requests }
SourcesWriter >> owedTargets [
	"What the image has and the files lack since a write failed, a read-only Array of Strings: 'Order >> total', 'the class Order', 'the package Shop'."
	| targets |
	targets := (owedPackages asArray sorted collect: [ :each | 'the package ', each asString ]) asOrderedCollection.
	owed keys sorted do: [ :each | | class keys |
		class := self boundClassNamed: each.
		keys := (owed at: each) at: 1.
		class == nil ifFalse: [
			keys isNil
				ifTrue: [ targets add: 'the class ', each asString ]
				ifFalse: [ keys do: [ :key | targets add: (self nameOf: key in: class) ] ] ] ].
	^ targets asArray asReadOnlyCopy
]

{ #category : #syncing }
SourcesWriter >> writeOwedOf: aClassName [
	"Write what aClassName's files still lack. Nothing for a class that is gone: its file is deleted by hand."
	"A class that was written for a subclass's sake in the same turn owes nothing any more."
	(owed includesKey: aClassName) ifFalse: [ ^ self answerWritten: #() warnings: #() ].
	(self boundClassNamed: aClassName) == nil ifTrue: [
		owed removeKey: aClassName.
		^ self answerWritten: #() warnings: #() ].
	^ self answerOf: [ self sync: aClassName packages: #() only: #() header: false ] for: 'the class ', aClassName
]

{ #category : #syncing }
SourcesWriter >> boundClassNamed: aClassName [
	"The class that has the name aClassName in the image, or nil. A class that was removed has none, though Smalltalk classNamed: finds it for as long as anything reaches it: its methods in a file would extend a class that no build knows."
	| value |
	value := Smalltalk at: aClassName asSymbol ifAbsent: [ nil ].
	^ (value ~~ nil and: [ Behavior isClass: value ]) ifTrue: [ value ] ifFalse: [ nil ]
]

{ #category : #syncing }
SourcesWriter >> answerOf: aBlock for: aText [
	"The answer of aBlock, which writes what is owed to what aText names, or a sentence where it fails: that one stays owed, and keeps no other from being written."
	^ aBlock on: Error do: [ :error | error return: (self answerWritten: #() warnings: { 'the files of ', aText, ' were not written: ', (error messageText ifNil: [ error class name ]) asString }) ]
]

{ #category : #syncing }
SourcesWriter >> warnOfMethodsInNoFile: aClass only: someKeysOrNil but: stayingKeys in: warnings [
	"The last net: whatever brought a method into the image, one that the files just written do not hold since its category names no package, or one whose files I do not write, is said, never lost in silence. Of the methods that someKeysOrNil name, or of every method of aClass, but for stayingKeys, which are in a file in their older form. A class of the kernel has methods of other packages of the kernel, which are in the kernel's files."
	| ofKernel packages staying wanted |
	packages := Dictionary new.
	ofKernel := (Behavior packageOf: aClass) notNil and: [ (self mayWrite: (Behavior packageOf: aClass)) not ].
	staying := stayingKeys asSet.
	wanted := self setOf: someKeysOrNil.
	{ aClass. Behavior classOf: aClass } do: [ :behavior |
		(renderer methodsOf: behavior) do: [ :method |
			((renderer isExtensionCategory: method category) and: [ (staying includes: (self keyOf: method)) not and: [ wanted isNil or: [ wanted includes: (self keyOf: method) ] ] ]) ifTrue: [
				| package |
				package := packages at: method category ifAbsentPut: [ (PackageManager packageOfCategory: method category) ifNotNil: [ :name | name asString ] ].
				(package notNil and: [ (self mayWrite: package) or: [ ofKernel and: [ someKeysOrNil isNil ] ] ]) ifFalse: [
					warnings add: (Behavior nameOf: behavior) asString, ' >> ', method selector asString, ' is in no file and would be gone after a restart: its category `', method category asString, '` names '
						, (package isNil ifTrue: [ 'no package that the image has (capitals count)' ] ifFalse: [ package, ', a package of the kernel, whose files a project never writes' ])
						, '. Save it in a category of a package of yours' ] ] ] ]
]

{ #category : #syncing }
SourcesWriter >> write: anUpdate only: someKeysOrNil header: aBoolean moving: goneKeysOrNil written: written warnings: warnings [
	"Make the file of anUpdate, a ClassFileUpdate, hold the image's methods that belong to it — only the chunks someKeysOrNil name, or all —, the header too when aBoolean; add its path to written when it was written, a sentence to warnings when it could not be read or written. A file that would not change is not written, nor one whose new text would not read back (text:readsBackAs:only:, slice WS-MC5). A chunk whose method belongs to another file now stays, and is among anUpdate's staying, but for those that goneKeysOrNil names: they are taken out. What anUpdate misses and what stays in it is set anew, for all of someKeysOrNil."
	| path methods bytes missed unread var text losses |
	path := anUpdate path.
	losses := OrderedCollection new.
	methods := self methodsOf: anUpdate subject kind: anUpdate kind package: anUpdate package.
	anUpdate keys: (methods collect: [ :each | self keyOf: each ]); staying: #().
	bytes := self bytesOf: anUpdate.
	"The second time it is read again: it has been written."
	anUpdate bytes: nil.
	missed := [ self keysIn: bytes differingFrom: methods only: someKeysOrNil ].
	"In a folder without a package.st no build reads what is there, so that all of it is missed: a file that lies there may have a method word for word."
	unread := [ someKeysOrNil isNil ifTrue: [ nil ] ifFalse: [ (missed value asArray, (someKeysOrNil asArray select: [ :key | anUpdate owns: key ])) asSet asArray ] ].
	(bytes notNil and: [ (self isFileOf: anUpdate subject bytes: bytes) not ]) ifTrue: [
		self say: (self textOfForeignFile: path bytes: bytes) in: warnings.
		^ anUpdate missed: someKeysOrNil ].
	bytes isNil
		ifTrue: [
			"No file: one is rendered whole when the image has something for it."
			(anUpdate isClassFile not and: [ methods isEmpty ]) ifTrue: [ ^ anUpdate finished ].
			(someKeysOrNil notNil and: [ someKeysOrNil noneSatisfy: [ :key | anUpdate owns: key ] ]) ifTrue: [ ^ anUpdate finished ].
			text := anUpdate isClassFile
				ifTrue: [ renderer tonelOfClass: anUpdate subject ]
				ifFalse: [ renderer tonelOfExtensionsOf: anUpdate subject inPackage: anUpdate package ] ]
		ifFalse: [
			| staying gone |
			gone := self setOf: goneKeysOrNil.
			staying := (self keysIn: bytes movedFrom: methods of: anUpdate subject only: someKeysOrNil) reject: [ :key | gone notNil and: [ gone includes: key ] ].
			text := self edit: (anUpdate isClassFile ifTrue: [ self bytes: bytes inPackage: anUpdate package ] ifFalse: [ bytes ]) class: anUpdate subject methods: methods only: someKeysOrNil staying: staying header: aBoolean losses: losses.
			text isNil ifTrue: [
				self say: path, ' was not written: it does not read as a Tonel class or extension file' in: warnings.
				^ anUpdate missed: someKeysOrNil ].
			anUpdate staying: staying.
			text = (bytes decodeUtf8From: 1 to: bytes size) ifTrue: [
				self writePackageFileOf: anUpdate package written: written warnings: warnings.
				^ (self lacksPackageFile: anUpdate package) ifTrue: [ anUpdate missed: unread value ] ifFalse: [ anUpdate finished ] ] ].
	(self text: text readsBackAs: methods onlyKeys: someKeysOrNil) ifFalse: [
		self say: path, ' was not written: its new text would not read back as the image''s methods, a file the next build could not read; the image keeps the change — report it with the method''s source' in: warnings.
		^ anUpdate missed: missed value ].
	"Where the file is new, or its class may have another superclass."
	(bytes isNil or: [ aBoolean ]) ifTrue: [
		(self writeClassBefore: anUpdate written: written warnings: warnings) ifNotNil: [ :name |
			self say: path, ' was not written: ', name, ', ', (anUpdate isClassFile ifTrue: [ 'its superclass' ] ifFalse: [ 'the class that it extends' ]), ', is in no file, and no build would take the project' in: warnings.
			^ anUpdate missed: missed value ] ].
	self writePackageFileOf: anUpdate package written: written warnings: warnings.
	(self lacksPackageFile: anUpdate package) ifTrue: [
		self say: path, ' was not written: ', anUpdate package, ' has no package.st yet, and no build would read it' in: warnings.
		^ anUpdate missed: unread value ].
	(self write: text to: path) ifTrue: [
		(written includes: path) ifFalse: [ written add: path ].
		losses isEmpty ifFalse: [
			self say: path, ' had what the image doesn''t keep, and no longer has it: ', (losses inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, '; ', each ] ]), '. Put it back by hand if somebody needs it' in: warnings ].
		bytes isNil ifTrue: [ self warnOfCapitalsOf: path in: warnings ].
		^ anUpdate finished ].
	self say: (self notWritten: path) in: warnings.
	"Written into the new file and not taken out of the old one: the next build would refuse both."
	goneKeysOrNil isNil ifFalse: [ goneKeysOrNil do: [ :key |
		self say: (self nameOf: key in: anUpdate subject), ' is in two files now, and no build takes that: delete it in ', path, ', or save again' in: warnings ] ].
	^ anUpdate missed: missed value
]

{ #category : #syncing }
SourcesWriter >> keysIn: bytesOrNil differingFrom: someMethods only: someKeysOrNil [
	"The keys among someKeysOrNil whose chunk in the file bytesOrNil is not what it should be by someMethods, the methods that belong to the file; nil for every chunk and the header."
	| chunks methods |
	someKeysOrNil isNil ifTrue: [ ^ nil ].
	chunks := self chunksByKeyOf: (bytesOrNil isNil ifTrue: [ nil ] ifFalse: [ self chunksOf: bytesOrNil ]).
	methods := self methodsByKeyOf: someMethods.
	^ someKeysOrNil select: [ :key | | chunk method |
		chunk := chunks at: (self wordOfKey: key) ifAbsent: [ nil ].
		method := methods at: (self wordOfKey: key) ifAbsent: [ nil ].
		chunk isNil
			ifTrue: [ method notNil ]
			ifFalse: [ method isNil or: [ (self chunk: chunk of: bytesOrNil holds: method) not ] ] ]
]

{ #category : #syncing }
SourcesWriter >> keysIn: bytes movedFrom: someMethods of: aClass only: someKeysOrNil [
	"The keys of the chunks in the file bytes, among someKeysOrNil or all, whose methods aClass has and which belong to another file than this one, whose methods are someMethods: they stand in another category now."
	| split methods wanted |
	split := self chunksOf: bytes.
	split isNil ifTrue: [ ^ #() ].
	methods := self methodsByKeyOf: someMethods.
	wanted := self setOf: someKeysOrNil.
	^ (((split at: 2) collect: [ :chunk | { chunk at: 4. chunk at: 5 } ]) asArray select: [ :key |
		(wanted isNil or: [ wanted includes: key ]) and: [
			(methods includesKey: (self wordOfKey: key)) not and: [
				(Behavior methodOf: ((key at: 1) == #class ifTrue: [ Behavior classOf: aClass ] ifFalse: [ aClass ]) at: (key at: 2)) notNil ] ] ])
]

{ #category : #syncing }
SourcesWriter >> writePackageFileOf: aPackageName written: written warnings: warnings [
	"Before a file of a package that was defined in the running image: its package.st, where there is none. An evaluation that defines a package writes no file, and without package.st no build would read the folder."
	| answer |
	(self lacksPackageFile: aPackageName) ifFalse: [ ^ self ].
	answer := self writePackage: aPackageName.
	self add: answer to: written and: warnings
]

{ #category : #syncing }
SourcesWriter >> writeClassBefore: anUpdate written: written warnings: warnings [
	"Before a file of a class: the class's own file where anUpdate is an extension of it, and its superclass's where it is its own, if an evaluation has defined that one and there is none. Without it no build would take the project. Answers the name of the class that is in no file even so, or nil."
	| class |
	class := anUpdate isClassFile ifTrue: [ Behavior superclassOf: anUpdate subject ] ifFalse: [ anUpdate subject ].
	(class == nil or: [ (self lacksClassFile: class) not ]) ifTrue: [ ^ nil ].
	anUpdate isClassFile
		ifTrue: [ self add: (self sync: (Behavior nameOf: class) packages: #() only: nil header: true) to: written and: warnings ]
		ifFalse: [ self write: (ClassFileUpdate of: class kind: #class package: (Behavior packageOf: class) asString) only: nil header: true moving: nil written: written warnings: warnings ].
	^ (self lacksClassFile: class) ifTrue: [ (Behavior nameOf: class) asString ] ifFalse: [ nil ]
]

{ #category : #syncing }
SourcesWriter >> lacksClassFile: aClass [
	"Whether aClass is a class of a package whose files I write, and was defined in the running image without a file. One whose file somebody has deleted is not: it stays deleted. Nor is one of a package that the image was built with from another folder than mine."
	| package path answer |
	package := Behavior packageOf: aClass.
	(package isNil or: [ (self mayWrite: package) not ]) ifTrue: [ ^ false ].
	path := (ClassFileUpdate of: aClass kind: #class package: package asString) path.
	(self read: path) isNil ifFalse: [ ^ false ].
	((self isBootPackage: package asSymbol) and: [ (self read: package asString, '/package.st') isNil ]) ifTrue: [ ^ false ].
	answer := self answerTo: { path } texts: false.
	^ answer isNil or: [ (answer at: 'files' ifAbsent: [ #() ]) isEmpty ]
]

{ #category : #syncing }
SourcesWriter >> add: anAnswer to: written and: warnings [
	"anAnswer's files and sentences among those of a larger one, each once."
	(anAnswer at: 1) do: [ :path | (written includes: path) ifFalse: [ written add: path ] ].
	(anAnswer at: 2) do: [ :text | (warnings includes: text) ifFalse: [ warnings add: text ] ]
]

{ #category : #syncing }
SourcesWriter >> lacksPackageFile: aPackageName [
	"Whether aPackageName is a package that was defined in the running image and has no package.st."
	^ (self isBootPackage: aPackageName asSymbol) not and: [ (self read: aPackageName asString, '/package.st') isNil ]
]

{ #category : #syncing }
SourcesWriter >> text: aString readsBackAs: someMethods onlyKeys: someKeysOrNil [
	"Whether the file text aString, about to be written, reads back as the image's methods (slice WS-MC5): cut as mt_syntax's reader cuts it (chunksOf:), it holds every chunk's side and selector once — the reader refuses a method defined twice in a file (since the slice's review) —, a chunk under the side and selector of each method of someMethods — of those someKeysOrNil name, when it names some —, and the chunk of each method someKeysOrNil name parses (Parser, the mirror of mt_syntax::parse_method) as that method's selector. So a rendering the next build could not read — until 0.7.0 one of a source that began with a comment — is never written: the image keeps the change and the warning says so. One parse at most; a whole file's chunks are checked by their keys."
	| bytes split keys methods |
	bytes := aString utf8Encoded.
	split := self chunksOf: bytes.
	split isNil ifTrue: [ ^ false ].
	keys := Dictionary new.
	(split at: 2) do: [ :each | | word |
		word := self wordOfKey: { each at: 4. each at: 5 }.
		(keys includesKey: word) ifTrue: [ ^ false ].
		keys at: word put: each ].
	someKeysOrNil isNil ifTrue: [ ^ someMethods allSatisfy: [ :each | keys includesKey: (self wordOfKey: (self keyOf: each)) ] ].
	methods := self methodsByKeyOf: someMethods.
	^ someKeysOrNil allSatisfy: [ :key | | method chunk |
		method := methods at: (self wordOfKey: key) ifAbsent: [ nil ].
		chunk := keys at: (self wordOfKey: key) ifAbsent: [ nil ].
		method isNil or: [ chunk notNil and: [
			([ (Parser parseMethod: (self sourceOfChunk: chunk of: bytes)) selector ] on: Error do: [ :error | error return: nil ]) = method selector ] ] ]
]

{ #category : #reading }
SourcesWriter >> bomSizeOf: bytes [
	"3 when the bytes begin with UTF-8's byte-order mark, which an editor on Windows may save and the build reads past (mt_syntax's file reader; slice WS-MC4, its review's m1), else 0. An edit keeps it where it was: the file's first bytes, before the header."
	^ (bytes size >= 3 and: [ (bytes at: 1) = 16rEF and: [ (bytes at: 2) = 16rBB and: [ (bytes at: 3) = 16rBF ] ] ])
		ifTrue: [ 3 ]
		ifFalse: [ 0 ]
]

{ #category : #syncing }
SourcesWriter >> bytes: bytes inPackage: aPackageName [
	"The class file bytes, in which a #package that names another package than the folder's, aPackageName, names that one: the class is in the folder's, and the file should not say otherwise. Anything else stays as it is."
	| headerEnd bom header named |
	headerEnd := self headerEndOf: bytes.
	headerEnd isNil ifTrue: [ ^ bytes ].
	bom := self bomSizeOf: bytes.
	header := bytes decodeUtf8From: bom + 1 to: headerEnd.
	(header includesSubstring: 'package') ifFalse: [ ^ bytes ].
	named := [ (ClassDefinitionReader read: header) extraAt: #package ] on: Error do: [ :error | error return: nil ].
	(named isNil or: [ named asString = aPackageName asString ]) ifTrue: [ ^ bytes ].
	^ ((bytes decodeUtf8From: 1 to: bom), (ClassDefinitionReader header: header inPackage: aPackageName), (bytes decodeUtf8From: headerEnd + 1 to: bytes size)) utf8Encoded
]

{ #category : #syncing }
SourcesWriter >> edit: bytes class: aClass methods: someMethods only: someKeysOrNil staying: stayingKeys header: aBoolean losses: losses [
	"The text of the Tonel file bytes with the chunks someKeysOrNil name (all, when nil) made the image's: a chunk whose method someMethods holds is kept when its source and category are the method's or its text is the method's rendering, and replaced by the rendering otherwise; a chunk whose method someMethods does not hold is removed with the blank lines before it, unless it is one of stayingKeys; a method of someMethods no chunk holds is added after the last method. The header is kept, or rendered from the image when aBoolean. nil when bytes do not read as a Tonel class or extension file."
	| split headerEnd out var next seen tail methods wanted staying lineEnd |
	split := self chunksOf: bytes.
	split isNil ifTrue: [ ^ nil ].
	lineEnd := self lineEndOf: bytes.
	methods := self methodsByKeyOf: someMethods.
	wanted := self setOf: someKeysOrNil.
	staying := stayingKeys asSet.
	headerEnd := split at: 1.
	out := StringBuilder new.
	aBoolean
		ifTrue: [ | bom |
			bom := self bomSizeOf: bytes.
			bom > 0 ifTrue: [ out nextPutAll: (bytes decodeUtf8From: 1 to: bom) ].
			self note: (self extrasOfHeader: (bytes decodeUtf8From: bom + 1 to: headerEnd)) of: 'the class''s header' in: losses.
			out nextPutAll: (self text: (self headerOf: aClass replacing: (bytes decodeUtf8From: bom + 1 to: headerEnd)) withLineEnds: lineEnd) ]
		ifFalse: [ out nextPutAll: (bytes decodeUtf8From: 1 to: headerEnd) ].
	next := headerEnd + 1.
	seen := Set new.
	(split at: 2) do: [ :chunk |
		| key method |
		key := { chunk at: 4. chunk at: 5 }.
		method := methods at: (self wordOfKey: key) ifAbsent: [ nil ].
		((wanted isNil or: [ wanted includes: key ]) and: [ method isNil and: [ (staying includes: key) not ] ])
			ifTrue: [ "Removed: drop the blank lines before it and the chunk." next := (chunk at: 3) + 1 ]
			ifFalse: [
				out nextPutAll: (bytes decodeUtf8From: next to: (chunk at: 1) - 1).
				method isNil
					ifTrue: [ out nextPutAll: (bytes decodeUtf8From: (chunk at: 1) to: (chunk at: 3)) ]
					ifFalse: [
						seen add: key.
						out nextPutAll: (((wanted isNil or: [ wanted includes: key ]) and: [ (self chunk: chunk of: bytes holds: method) not ])
							ifTrue: [
								self note: (self extrasOfChunk: chunk of: bytes) of: (self nameOf: key in: aClass) in: losses.
								self text: (self renderingOf: method) withLineEnds: lineEnd ]
							ifFalse: [ bytes decodeUtf8From: (chunk at: 1) to: (chunk at: 3) ]) ].
				next := (chunk at: 3) + 1 ] ].
	tail := bytes decodeUtf8From: next to: bytes size.
	someMethods do: [ :method |
		| key |
		key := self keyOf: method.
		((wanted isNil or: [ wanted includes: key ]) and: [ (seen includes: key) not ]) ifTrue: [
			out nextPutAll: lineEnd; nextPutAll: lineEnd; nextPutAll: (self text: (self renderingOf: method) withLineEnds: lineEnd) ] ].
	out nextPutAll: tail.
	(tail isEmpty or: [ tail last ~= Character lf ]) ifTrue: [ out nextPutAll: lineEnd ].
	^ out contents
]

{ #category : #'line ends' }
SourcesWriter >> lineEndOf: bytesOrNil [
	"The line end of a file's first line, CRLF or LF, in which a save writes what is new in it: a checkout on Windows gives every file CRLF. LF for no file, and for one of a single line."
	| first |
	bytesOrNil isNil ifTrue: [ ^ Character lf asString ].
	first := self indexOf: 10 in: bytesOrNil from: 1.
	^ (first notNil and: [ first > 1 and: [ (bytesOrNil at: first - 1) = 13 ] ])
		ifTrue: [ String with: Character cr with: Character lf ]
		ifFalse: [ Character lf asString ]
]

{ #category : #'line ends' }
SourcesWriter >> text: aString withLineEnds: anEnd [
	"aString, a part of a file, with anEnd for each of its line ends, CRLF or LF, but for those in a string literal, where they are its value, and a character that a $ stands before. Over the bytes, since a text beyond ASCII is slow to read by its characters."
	| bytes size out var at var from var quote var kept |
	((anEnd size = 1 and: [ (aString includes: Character cr) not ]) or: [ (aString includes: Character lf) not ]) ifTrue: [ ^ aString ].
	bytes := aString utf8Encoded.
	size := bytes size.
	out := StringBuilder new.
	at := 1.
	from := 1.
	quote := 0.
	kept := 0.
	[ at <= size ] whileTrue: [ | byte |
		byte := bytes at: at.
		(quote = 0 and: [ byte = 36 ])
			ifTrue: [
				kept := at + 1.
				at := at + 2 ]
			ifFalse: [
				quote = 0
					ifTrue: [ (byte = 39 or: [ byte = 34 ]) ifTrue: [ quote := byte ] ]
					ifFalse: [ byte = quote ifTrue: [ quote := 0 ] ].
				(byte = 10 and: [ quote ~= 39 ]) ifTrue: [ | stop |
					stop := (at > from and: [ at - 1 > kept and: [ (bytes at: at - 1) = 13 ] ]) ifTrue: [ at - 2 ] ifFalse: [ at - 1 ].
					out nextPutAll: (bytes decodeUtf8From: from to: stop); nextPutAll: anEnd.
					from := at + 1 ].
				at := at + 1 ] ].
	^ (out nextPutAll: (bytes decodeUtf8From: from to: size); contents)
]

{ #category : #'line ends' }
SourcesWriter >> source: aString saysTheSameAs: anotherString [
	"Whether two sources of a method, or two parts of a file, are the same but for the line ends, CRLF or LF, outside of their string literals."
	| lf |
	aString = anotherString ifTrue: [ ^ true ].
	((aString includes: Character cr) or: [ anotherString includes: Character cr ]) ifFalse: [ ^ false ].
	lf := Character lf asString.
	^ (self text: aString withLineEnds: lf) = (self text: anotherString withLineEnds: lf)
]

{ #category : #syncing }
SourcesWriter >> extrasOfHeader: aString [
	"What a class file's header has and the image doesn't keep: the keys that the reader doesn't know, such as #traits, and #tag and #package."
	| definition |
	definition := [ ClassDefinitionReader read: aString ] on: Error do: [ :error | ^ #() ].
	^ ((definition extra ifNil: [ #() ]) collect: [ :each | each key printString ]) asArray
]

{ #category : #syncing }
SourcesWriter >> extrasOfChunk: aChunk of: bytes [
	"What a file has before a method and the image doesn't keep: other keys than #category in the dictionary, and a comment after it."
	| extras |
	(aChunk at: 8) isNil ifTrue: [ ^ #() ].
	extras := OrderedCollection new.
	([ ClassDefinitionReader keysIn: (bytes decodeUtf8From: (aChunk at: 1) to: (aChunk at: 8)) ] on: Error do: [ :error | error return: #() ])
		do: [ :key | key == #category ifFalse: [ extras add: key printString ] ].
	(bytes decodeUtf8From: (aChunk at: 8) + 1 to: (aChunk at: 2) - 1) trimmed isEmpty ifFalse: [ extras add: 'the comment after the dictionary' ].
	^ extras asArray
]

{ #category : #syncing }
SourcesWriter >> note: someExtras of: aName in: losses [
	"Words for what a save of aName leaves out, among losses."
	someExtras isEmpty ifTrue: [ ^ self ].
	losses add: (someExtras inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ', ', each ] ]), ' of ', aName
]

{ #category : #chunks }
SourcesWriter >> chunk: aChunk of: bytes holds: aMethod [
	"Whether the chunk is aMethod as it stands: its source — the pattern, a space and the body, as the Tonel reader keeps it — or its text after the category is that of the method's rendering, and its category is the method's (categoryOfChunk:of:). Line ends are form in both (source:saysTheSameAs:). A method without a category, and one with the word for that, are the same."
	| rendering metadata |
	(self source: (self sourceOfChunk: aChunk of: bytes) saysTheSameAs: aMethod sourceCode) ifTrue: [ ^ self chunk: aChunk of: bytes isInCategoryOf: aMethod ].
	rendering := self renderingOf: aMethod.
	metadata := (self metadataOf: aMethod), (String with: Character lf).
	^ (self
		source: (bytes decodeUtf8From: (aChunk at: 2) to: (aChunk at: 3))
		saysTheSameAs: ((rendering beginsWith: metadata) ifTrue: [ rendering copyFrom: metadata size + 1 to: rendering size ] ifFalse: [ rendering ]))
			and: [ self chunk: aChunk of: bytes isInCategoryOf: aMethod ]
]

{ #category : #chunks }
SourcesWriter >> chunk: aChunk of: bytes saysTheSameAs: anotherChunk of: otherBytes [
	"Whether a method is the same in two versions of a file, which may differ in form. Nothing has changed on disk then, whatever the image has by now."
	^ (self source: (self sourceOfChunk: aChunk of: bytes) saysTheSameAs: (self sourceOfChunk: anotherChunk of: otherBytes))
		and: [ (self isRead: anotherChunk of: otherBytes) and: [ (self categoryOfChunk: aChunk of: bytes) = (self categoryOfChunk: anotherChunk of: otherBytes) ] ]
]

{ #category : #chunks }
SourcesWriter >> chunk: aChunk of: bytes isInCategoryOf: aMethod [
	| mine theirs |
	((aChunk at: 8) notNil and: [ (bytes decodeUtf8From: (aChunk at: 1) to: (aChunk at: 8)) = (self metadataOf: aMethod) ]) ifTrue: [ ^ true ].
	mine := aMethod category.
	theirs := self categoryOfChunk: aChunk of: bytes.
	^ mine = theirs or: [ { mine. theirs } allSatisfy: [ :each | each isNil or: [ each = #'as yet unclassified' ] ] ]
]

{ #category : #rendering }
SourcesWriter >> renderingOf: aMethod [
	"The method's chunk as code.export renders it (ToolSession >> tonelOfMethod:of:), without its final line break — cut from the bytes: a String's copyFrom:to: reads it character by character, which a text beyond ASCII makes quadratic."
	| text bytes |
	text := renderer tonelOfMethod: aMethod of: aMethod methodClass.
	bytes := text utf8Encoded.
	^ (bytes notEmpty and: [ bytes last = 10 ])
		ifTrue: [ bytes decodeUtf8From: 1 to: bytes size - 1 ]
		ifFalse: [ text ]
]

{ #category : #rendering }
SourcesWriter >> metadataOf: aMethod [
	"The method's metadata line as code.export renders it: { #category : #protocol }."
	^ '{ #category : ', (renderer categoryLiteralOf: aMethod), ' }'
]

{ #category : #rendering }
SourcesWriter >> headerOf: aClass replacing: aHeaderString [
	"The comment and class header of aClass rendered from the image (ToolSession >> definitionOf:extras:), with the #type and #exportDescriber of aHeaderString — the header the file had — where the image cannot answer them: #variable, which no reflection tells from #normal, and the export describer, which the image does not keep (ADR-016 section 4)."
	| out |
	out := StringBuilder new.
	(Behavior commentOf: aClass) ifNotNil: [ :comment |
		comment isEmpty ifFalse: [ out nextPut: $"; nextPutAll: (renderer doubledQuotes: comment); nextPut: $"; lf ] ].
	out nextPutAll: (renderer definitionOf: aClass extras: (self headerExtrasOf: aHeaderString)).
	^ out contents
]

{ #category : #rendering }
SourcesWriter >> headerExtrasOf: aHeaderString [
	"The #type and #exportDescriber aHeaderString — a file's comment and Class header — declares, as a Dictionary with the keys 'type' and 'exportDescriber' (Symbols), read by the in-image header reader (ClassDefinitionReader); empty when it does not read."
	| extras definition |
	extras := Dictionary new.
	definition := [ ClassDefinitionReader read: aHeaderString ] on: Error do: [ :error | error return: nil ].
	definition isNil ifTrue: [ ^ extras ].
	(definition type notNil and: [ definition type ~~ #normal ]) ifTrue: [ extras at: 'type' put: definition type ].
	definition exportDescriber ifNotNil: [ :describer | extras at: 'exportDescriber' put: describer ].
	^ extras
]

{ #category : #rendering }
SourcesWriter >> tonelOfPackage: aPackage [
	"The package.st of aPackage (a Package record): its comment in double quotes, then Package { #name, #requires, and the policies when they are not #immutable } as the corpus writes it."
	| out |
	out := StringBuilder new.
	aPackage comment ifNotNil: [ :comment |
		comment isEmpty ifFalse: [ out nextPut: $"; nextPutAll: (renderer doubledQuotes: comment); nextPut: $"; lf ] ].
	out nextPutAll: 'Package {'; lf; tab; nextPutAll: '#name : '; nextPutAll: aPackage name asSymbol printString; nextPut: $,; lf.
	out tab; nextPutAll: '#requires : [ '.
	aPackage requires do: [ :each | out nextPutAll: each asSymbol printString ] separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: (aPackage requires isEmpty ifTrue: [ ']' ] ifFalse: [ ' ]' ]).
	aPackage temporaries == #classic ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#temporaries : #classic' ].
	aPackage classVariables == #classic ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#classVariables : #classic' ].
	out lf; nextPutAll: '}'; lf.
	^ out contents
]

{ #category : #methods }
SourcesWriter >> methodsOf: aClass kind: aKind package: aPackageName [
	"The image's methods that belong to the file: for the class file aClass's own methods of both sides, the class side first, the generated initializeDeclaredBindings left out (ToolSession >> ownMethodsOf:); for an extension file the methods of both sides filed under *aPackageName. None for a package that was removed, though its folder may be there still: what its star names is another package's then."
	aKind == #class ifTrue: [ ^ (renderer ownMethodsOf: (Behavior classOf: aClass)), (renderer ownMethodsOf: aClass) ].
	(PackageManager includesPackage: aPackageName asSymbol) ifFalse: [ ^ #() ].
	^ (renderer extensionMethodsOf: (Behavior classOf: aClass) forPackage: aPackageName), (renderer extensionMethodsOf: aClass forPackage: aPackageName)
]

{ #category : #methods }
SourcesWriter >> keyOf: aMethod [
	"{ side. selector } of a method: #class for a metaclass's, #instance otherwise. One step of compareSteps."
	compareSteps := compareSteps + 1.
	^ { (Behavior isMeta: aMethod methodClass) ifTrue: [ #class ] ifFalse: [ #instance ]. aMethod selector }
]

{ #category : #methods }
SourcesWriter >> methodsByKeyOf: someMethods [
	"someMethods by their keys' words (wordOfKey:). Every loop over the chunks of a file or over keys asks here, since a look through all methods for each
	makes a save grow with the square of the class."
	| methods |
	methods := Dictionary new.
	someMethods do: [ :each | methods at: (self wordOfKey: (self keyOf: each)) put: each ].
	^ methods
]

{ #category : #methods }
SourcesWriter >> setOf: someKeysOrNil [
	^ someKeysOrNil isNil ifTrue: [ nil ] ifFalse: [ someKeysOrNil asSet ]
]

{ #category : #methods }
SourcesWriter >> extensionCategoriesOf: aClass [
	"The extension categories (*Package, *Package-protocol) of aClass's methods of both sides."
	^ renderer extensionCategoriesOf: aClass
]

{ #category : #methods }
SourcesWriter >> packagesOfCategories: someCategories [
	"The packages that the extension categories someCategories name, each once, as Strings (PackageManager packagesOfCategories:, one request)."
	someCategories isEmpty ifTrue: [ ^ #() ].
	^ (((PackageManager packagesOfCategories: someCategories) reject: [ :each | each isNil ]) collect: [ :each | each asString ]) asSet asArray
]

{ #category : #files }
SourcesWriter >> read: aRelativePath [
	"The bytes of the file aRelativePath names under the directory, or nil when it does not exist or cannot be read."
	^ [ files read: directory, '/', aRelativePath ] on: Error do: [ :error | error return: nil ]
]

{ #category : #files }
SourcesWriter >> write: aString to: aRelativePath [
	"Replace the file aRelativePath names under the directory with aString's bytes; whether it was written. A file that changed on disk is refused, unless a comparison finds that it changed in form alone: then once more."
	(self tryToWrite: aString to: aRelativePath) ifTrue: [ ^ true ].
	(lastRefusal notNil and: [ lastRefusal beginsWith: 'conflict:' ]) ifFalse: [ ^ false ].
	self look: { aRelativePath } asReadOnlyCopy.
	^ (diverged includesKey: aRelativePath) not and: [ self tryToWrite: aString to: aRelativePath ]
]

{ #category : #files }
SourcesWriter >> tryToWrite: aString to: aRelativePath [
	"write:to: once. Since slice WS-MV5 the reason of a refusal is kept (lastRefusal; reasonOfRefusal:of:), so that the warning names a conflict or a read-only process (notWritten:)."
	lastRefusal := nil.
	^ [ files write: directory, '/', aRelativePath contents: aString. true ]
		on: Error
		do: [ :error |
			lastRefusal := self reasonOfRefusal: error of: aRelativePath.
			error return: false ]
]

{ #category : #files }
SourcesWriter >> reasonOfRefusal: anError of: aRelativePath [
	"Why a write of aRelativePath was refused (slice WS-MV5): a host primitive that fails says no more than that (SystemFile's body signals its own text), so the floor and the poll are asked — a process that serves the project read-only, a file that differs from what the image last read or wrote there (the host's compare, ADR-035 K.7) —; else the error's text. A text that says it already (a test's file access) is kept."
	| text answer |
	text := anError messageText ifNotNil: [ :each | each asString ].
	(text notNil and: [ (text beginsWith: 'conflict:') or: [ text beginsWith: 'readOnly:' ] ]) ifTrue: [ ^ text ].
	self readOnly ifNotNil: [ :writer | ^ 'readOnly: this process reads the project only — ', writer, ' writes it — and writes no file' ].
	answer := [ Json parse: (self host diverged: { aRelativePath } asReadOnlyCopy texts: false) ] on: Error do: [ :error | error return: nil ].
	((answer isKindOf: Dictionary) and: [ (answer at: 'files' ifAbsent: [ #() ]) notEmpty ])
		ifTrue: [ ^ 'conflict: ', aRelativePath, ' changed on disk since the image read or wrote it' ].
	(self packageInCapitalsOf: (aRelativePath copyFrom: 1 to: (aRelativePath indexOf: $/) - 1)) ifNotNil: [ :other |
		^ 'notWritten: its folder is that of ', other, ' here. The two names differ in capitals alone, and on a Mac and on Windows that is one folder. Give the new package another name' ].
	(Package isFolderName: (aRelativePath copyFrom: 1 to: (aRelativePath indexOf: $/) - 1)) ifFalse: [
		^ 'notWritten: the tools write packages whose names have ', Package wordsOfFolderNames, '. Give the package such a name, in its package.st, for its folder and behind the star of its categories' ].
	(foreign notNil and: [ foreign includesKey: aRelativePath ]) ifTrue: [
		^ 'notWritten: its folder is a link, and the tools write through none. Take the method out of the file there, and save again' ].
	((aRelativePath endsWith: '/package.st') or: [ (self read: (aRelativePath copyFrom: 1 to: (aRelativePath indexOf: $/)), 'package.st') notNil ]) ifFalse: [
		^ 'notWritten: its folder has no package.st, and no build would read it. Put the package.st back, and save again' ].
	^ text
]

{ #category : #files }
SourcesWriter >> notWritten: aRelativePath [
	"The warning for a file the host refused or could not write: since slice WS-MV5 (ADR-035 K.7) a file that changed on disk since the image read or wrote it — never overwritten — and a process that serves the project read-only say so, with the way on."
	(lastRefusal notNil and: [ lastRefusal beginsWith: 'conflict:' ]) ifTrue: [
		^ aRelativePath, ' was not written: it changed on disk since the image read or wrote it (a hand edit, a checkout, another process) and is never overwritten; the image keeps the change — take the file''s version in first (Load from disk… in the browser, adopt_changes over MCP), then save again' ].
	(lastRefusal notNil and: [ lastRefusal beginsWith: 'readOnly:' ]) ifTrue: [
		^ aRelativePath, ' was not written: ', (lastRefusal copyFrom: 11 to: lastRefusal size) ].
	(lastRefusal notNil and: [ lastRefusal beginsWith: 'notWritten:' ]) ifTrue: [
		^ aRelativePath, ' was not written, the image alone has the change: ', (lastRefusal copyFrom: 13 to: lastRefusal size) ].
	^ aRelativePath, ' was not written: the host refused the write or could not complete it', (application isNil ifTrue: [ ' (manytalk serve --sources-dir grants the Tonel files of one directory)' ] ifFalse: [ ', as where the file or its folder is write-protected or the disk is full' ]), '; the image keeps the change'
]

{ #category : #files }
SourcesWriter >> answerWritten: someWritten warnings: someWarnings [
	"The reply of a request: a read-only { written. warnings } of read-only Arrays of Strings, which crosses back to the asking session as data."
	^ { someWritten asArray asReadOnlyCopy. someWarnings asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #reading }
SourcesWriter >> chunksOf: bytes [
	"A Tonel class or extension file's bytes cut as mt_syntax's reader cuts them: { headerEnd. chunks }, headerEnd the index of the } closing the Class or Extension dictionary, chunks one Array per method in file order, { start. definition. end. side. selector. pattern. bracket. metadataEnd } — start the index of its metadata's { (or of its class name without metadata), definition of its class name, end of the ] closing its body, side #instance or #class, selector a Symbol, pattern the index of the pattern's first byte, bracket of the [ opening the body, metadataEnd of the } closing the metadata or nil. nil when the bytes do not read so. Bytes, not characters: every delimiter is ASCII, and UTF-8 never repeats an ASCII byte inside a character."
	| size var pos headerEnd chunks |
	size := bytes size.
	headerEnd := self headerEndOf: bytes.
	headerEnd isNil ifTrue: [ ^ nil ].
	chunks := OrderedCollection new.
	pos := headerEnd + 1.
	[ pos := self skipSpaceAndComments: bytes from: pos. pos <= size ] whileTrue: [
		| start var metadataEnd definition nameEnd var side patternStart bracket end |
		start := pos.
		metadataEnd := nil.
		(bytes at: pos) = 123 ifTrue: [
			metadataEnd := self closing: bytes from: pos.
			metadataEnd isNil ifTrue: [ ^ nil ].
			pos := self skipSpaceAndComments: bytes from: metadataEnd + 1 ].
		definition := pos.
		nameEnd := self skipName: bytes from: pos.
		nameEnd = definition ifTrue: [ ^ nil ].
		pos := self skipSpace: bytes from: nameEnd.
		side := #instance.
		((self bytes: bytes at: pos are: 'class') and: [ (self isNameByte: (self byteOf: bytes at: pos + 5)) not ]) ifTrue: [
			side := #class.
			pos := self skipSpace: bytes from: pos + 5 ].
		(self bytes: bytes at: pos are: '>>') ifFalse: [ ^ nil ].
		patternStart := self skipSpace: bytes from: pos + 2.
		bracket := self indexOf: 91 in: bytes from: patternStart.
		bracket isNil ifTrue: [ ^ nil ].
		end := self bodyEnd: bytes from: bracket.
		end isNil ifTrue: [ ^ nil ].
		chunks add: { start. definition. end. side. self selectorOfPattern: (bytes decodeUtf8From: patternStart to: bracket - 1). patternStart. bracket. metadataEnd }.
		pos := end + 1 ].
	^ { headerEnd. chunks asArray }
]

{ #category : #reading }
SourcesWriter >> headerEndOf: bytes [
	"The index of the } closing the Class or Extension dictionary of a Tonel file's bytes — after a byte-order mark (bomSizeOf:), the leading comment and the keyword —, or nil when they do not begin so."
	| var pos |
	pos := self skipSpaceAndComments: bytes from: (self bomSizeOf: bytes) + 1.
	pos := self skipName: bytes from: pos.
	pos := self skipSpace: bytes from: pos.
	(pos <= bytes size and: [ (bytes at: pos) = 123 ]) ifFalse: [ ^ nil ].
	^ self closing: bytes from: pos
]

{ #category : #reading }
SourcesWriter >> bodyEnd: bytes from: aBracket [
	"The index of the ] matching the [ at aBracket, a method body's, as mt_syntax's reader finds it (method_body_end): brackets counted outside strings, comments, character literals, quoted symbols and literal arrays; nil without one."
	| size var pos var depth var byte |
	size := bytes size.
	pos := aBracket + 1.
	depth := 1.
	[ pos <= size ] whileTrue: [
		byte := bytes at: pos.
		byte = 91
			ifTrue: [ depth := depth + 1. pos := pos + 1 ]
			ifFalse: [
				byte = 93
					ifTrue: [
						depth := depth - 1.
						depth = 0 ifTrue: [ ^ pos ].
						pos := pos + 1 ]
					ifFalse: [ pos := self skipToken: bytes at: pos inArray: false ] ].
		pos isNil ifTrue: [ ^ nil ] ].
	^ nil
]

{ #category : #reading }
SourcesWriter >> skipToken: bytes at: pos inArray: aBoolean [
	"The index after the string, comment, character literal, quoted symbol or literal array starting at pos, or pos + 1 for any other byte; nil for an unterminated one. In a literal array (aBoolean) a byte array #[ ... ] is skipped whole, as the reader does."
	| byte |
	byte := bytes at: pos.
	byte = 39 ifTrue: [ ^ self stringEnd: bytes from: pos ].
	byte = 34 ifTrue: [ ^ (self indexOf: 34 in: bytes from: pos + 1) ifNotNil: [ :close | close + 1 ] ].
	byte = 36 ifTrue: [ ^ self characterEnd: bytes from: pos + 1 ].
	byte = 35 ifTrue: [ | following |
		following := self byteOf: bytes at: pos + 1.
		following = 39 ifTrue: [ ^ self stringEnd: bytes from: pos + 1 ].
		following = 40 ifTrue: [ ^ self literalArrayEnd: bytes from: pos + 1 ].
		(aBoolean and: [ following = 91 ]) ifTrue: [ ^ (self indexOf: 93 in: bytes from: pos + 2) ifNotNil: [ :close | close + 1 ] ] ].
	^ pos + 1
]

{ #category : #reading }
SourcesWriter >> stringEnd: bytes from: aQuote [
	"The index after the string whose opening quote is at aQuote ('' standing for one quote), or nil."
	| size var pos |
	size := bytes size.
	pos := aQuote + 1.
	[ pos <= size ] whileTrue: [
		(bytes at: pos) = 39 ifTrue: [
			(pos < size and: [ (bytes at: pos + 1) = 39 ])
				ifTrue: [ pos := pos + 1 ]
				ifFalse: [ ^ pos + 1 ] ].
		pos := pos + 1 ].
	^ nil
]

{ #category : #reading }
SourcesWriter >> characterEnd: bytes from: aStart [
	"The index after the one UTF-8 character starting at aStart (a character literal's, after its $)."
	| byte |
	aStart > bytes size ifTrue: [ ^ aStart ].
	byte := bytes at: aStart.
	byte < 128 ifTrue: [ ^ aStart + 1 ].
	byte >= 240 ifTrue: [ ^ aStart + 4 ].
	byte >= 224 ifTrue: [ ^ aStart + 3 ].
	^ aStart + 2
]

{ #category : #reading }
SourcesWriter >> literalArrayEnd: bytes from: aParenthesis [
	"The index after the ) matching the ( at aParenthesis of a literal array (skip_literal_array: brackets inside are symbols, not counted), or nil."
	| size var pos var depth var byte |
	size := bytes size.
	pos := aParenthesis + 1.
	depth := 1.
	[ pos <= size ] whileTrue: [
		byte := bytes at: pos.
		byte = 40
			ifTrue: [ depth := depth + 1. pos := pos + 1 ]
			ifFalse: [
				byte = 41
					ifTrue: [
						depth := depth - 1.
						pos := pos + 1.
						depth = 0 ifTrue: [ ^ pos ] ]
					ifFalse: [ pos := self skipToken: bytes at: pos inArray: true ] ].
		pos isNil ifTrue: [ ^ nil ] ].
	^ nil
]

{ #category : #reading }
SourcesWriter >> closing: bytes from: anOpening [
	"The index of the } matching the { at anOpening — a STON dictionary: a header or a method's metadata —, braces counted outside strings and comments, or nil."
	| size var pos var depth var byte |
	size := bytes size.
	pos := anOpening + 1.
	depth := 1.
	[ pos <= size ] whileTrue: [
		byte := bytes at: pos.
		byte = 123
			ifTrue: [ depth := depth + 1. pos := pos + 1 ]
			ifFalse: [
				byte = 125
					ifTrue: [
						depth := depth - 1.
						depth = 0 ifTrue: [ ^ pos ].
						pos := pos + 1 ]
					ifFalse: [
						byte = 39
							ifTrue: [ pos := self stringEnd: bytes from: pos ]
							ifFalse: [
								byte = 34
									ifTrue: [ pos := (self indexOf: 34 in: bytes from: pos + 1) ifNotNil: [ :close | close + 1 ] ]
									ifFalse: [ pos := pos + 1 ] ] ] ].
		pos isNil ifTrue: [ ^ nil ] ].
	^ nil
]

{ #category : #reading }
SourcesWriter >> skipSpace: bytes from: aStart [
	"The index of the first byte from aStart that is not white space."
	| size var pos |
	size := bytes size.
	pos := aStart.
	[ pos <= size and: [ self isSpaceByte: (bytes at: pos) ] ] whileTrue: [ pos := pos + 1 ].
	^ pos
]

{ #category : #reading }
SourcesWriter >> skipSpaceAndComments: bytes from: aStart [
	"The index of the first byte from aStart that is neither white space nor inside a comment."
	| var pos var close |
	pos := self skipSpace: bytes from: aStart.
	[ pos <= bytes size and: [ (bytes at: pos) = 34 ] ] whileTrue: [
		close := self indexOf: 34 in: bytes from: pos + 1.
		close isNil ifTrue: [ ^ bytes size + 1 ].
		pos := self skipSpace: bytes from: close + 1 ].
	^ pos
]

{ #category : #reading }
SourcesWriter >> skipName: bytes from: aStart [
	"The index after the identifier starting at aStart (aStart itself when none does)."
	| size var pos |
	size := bytes size.
	pos := aStart.
	[ pos <= size and: [ self isNameByte: (bytes at: pos) ] ] whileTrue: [ pos := pos + 1 ].
	^ pos
]

{ #category : #reading }
SourcesWriter >> indexOf: aByte in: bytes from: aStart [
	"The index of the first aByte at or after aStart, or nil."
	| size var pos |
	size := bytes size.
	pos := aStart.
	[ pos <= size ] whileTrue: [
		(bytes at: pos) = aByte ifTrue: [ ^ pos ].
		pos := pos + 1 ].
	^ nil
]

{ #category : #reading }
SourcesWriter >> bytes: bytes at: aStart are: anAsciiString [
	"Whether the bytes from aStart spell anAsciiString."
	aStart + anAsciiString size - 1 > bytes size ifTrue: [ ^ false ].
	1 to: anAsciiString size do: [ :i |
		(bytes at: aStart + i - 1) = (anAsciiString at: i) codePoint ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #reading }
SourcesWriter >> byteOf: bytes at: anIndex [
	"The byte at anIndex, or 0 past the end."
	^ anIndex <= bytes size ifTrue: [ bytes at: anIndex ] ifFalse: [ 0 ]
]

{ #category : #reading }
SourcesWriter >> isSpaceByte: aByte [
	"Space, tab, line feed, carriage return, form feed."
	^ aByte = 32 or: [ aByte = 9 or: [ aByte = 10 or: [ aByte = 13 or: [ aByte = 12 ] ] ] ]
]

{ #category : #reading }
SourcesWriter >> isNameByte: aByte [
	"An ASCII letter, digit or underscore: a byte of an identifier."
	^ (aByte between: 97 and: 122) or: [ (aByte between: 65 and: 90) or: [ (aByte between: 48 and: 57) or: [ aByte = 95 ] ] ]
]

{ #category : #reading }
SourcesWriter >> selectorOfPattern: aPattern [
	"The selector a method pattern declares — a unary selector, a binary operator, or the keywords of a keyword pattern joined —, read by the compiler's Scanner, which skips the comments mt_syntax's reader lets a hand-written definition line hold before the pattern and between its parts (slice WS-MC5; until 0.7.0 a comment was taken for the selector, so that a save into such a file added the method again, a file the next build refused); nil for a pattern that is none of these."
	| scanner var kind keywords |
	scanner := Scanner on: aPattern.
	kind := scanner next.
	(kind == #identifier or: [ kind == #binary ]) ifTrue: [ ^ scanner tokenText asSymbol ].
	kind == #keyword ifFalse: [ ^ nil ].
	keywords := StringBuilder new.
	[ kind == #keyword ] whileTrue: [
		keywords nextPutAll: scanner tokenText.
		scanner next == #identifier ifFalse: [ ^ keywords contents asSymbol ].
		kind := scanner next ].
	^ keywords contents asSymbol
]

{ #category : #'disk changes' }
SourcesWriter class >> pollIntervalMillis [
	"How often a connected tab's session has me poll at most (ADR-035 K.8: every two seconds while a tab is connected; pollIfDue); the MCP endpoint's poll before each call is not held to it."
	^ 2000
]

{ #category : #'disk changes' }
SourcesWriter >> host [
	"The host's half of the poll (slice WS-MV5): SystemSources, or the tests' file access when it answers diverged:texts: (RecordingFiles keeps bases of its own)."
	^ (files respondsTo: #diverged:texts:) ifTrue: [ files ] ifFalse: [ SystemSources ]
]

{ #category : #'disk changes' }
SourcesWriter >> compareSteps [
	"How many steps my comparisons of files with the image took so far — a chunk cut out and filed, a target compared —: the work a poll does, counted for the tests (the review of slice WS-MV5, M2: the work is linear in a file's chunks, and a poll redoes none for a file it compared at the same hashes and epoch)."
	^ compareSteps
]

{ #category : #requests }
SourcesWriter >> readOnly [
	"The process that writes the project, in words, when this one serves it read-only (ADR-035 K6 (b); slice WS-MV5): the host's word — since slice WS-MV10 read again whenever it is asked, and at every poll (refloor, floorFrom:), a call that lists no file, so that a take-over is seen at the next check whether or not anything polled; nil when this process may write."
	^ self refloor
]

{ #category : #requests }
SourcesWriter >> hostFloor [
	"The floor as the host has it now (ADR-035 K.7; slice WS-MV10), mine unchanged: { the process that writes the project in words — while a take-over's journal waits, the writer before —, nil when this one writes. whether this process took writing over and its change journal waits for the image to start it (takingOver). where the take-over set aside the session the writer before left without its stop, or nil (setAside; the review of the slice) }, plain data; nil when the host cannot be asked."
	| light aside |
	light := [ Json parse: (self host diverged: #() texts: false) ] on: Error do: [ :error | error return: nil ].
	(light isKindOf: Dictionary) ifFalse: [ ^ nil ].
	aside := light at: 'setAside' ifAbsent: [ nil ].
	^ { light at: 'readOnly' ifAbsent: [ nil ]. (light at: 'takingOver' ifAbsent: [ false ]) == true. (aside isKindOf: String) ifTrue: [ aside ] ifFalse: [ nil ] } asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> refloor [
	"Read the floor from the host again now (ADR-035 K.7; slice WS-MV10) — the MCP endpoint asks once the change journal a take-over opened records —, and answer it as readOnly does. A host that cannot be asked leaves nothing refused (no sources root, no floor)."
	| light |
	light := [ Json parse: (self host diverged: #() texts: false) ] on: Error do: [ :error | error return: nil ].
	(light isKindOf: Dictionary)
		ifTrue: [ self floorFrom: light ]
		ifFalse: [ floor == #unknown ifTrue: [ floor := nil ] ].
	^ floor
]

{ #category : #'disk changes' }
SourcesWriter >> floorFrom: aPollAnswer [
	"The floor a poll's answer gives (ADR-035 K.7; slice WS-MV10): its readOnly, the process that writes the project in words, or nil when this process writes — the writer ended and this process took writing over, or it wrote from its start. While a take-over's change journal waits for the image (takingOver) the host still names the writer before, so every write stays refused until the MCP endpoint started the journal and asks me again (refloor)."
	| words |
	words := aPollAnswer at: 'readOnly' ifAbsent: [ nil ].
	(words isNil or: [ words isKindOf: String ]) ifFalse: [ ^ self ].
	floor := words
]

{ #category : #'disk changes' }
SourcesWriter class >> holderOf: aWriterString [
	"The holder a writer's words name (slice WS-MV10, its review): 'process <pid>' — the words' start up to the pid's last digit —, else the words whole (another process, a description of no process); nil for nil. A writer that describes itself anew keeps its holder: no new writer."
	| var end |
	aWriterString isNil ifTrue: [ ^ nil ].
	(aWriterString beginsWith: 'process ') ifFalse: [ ^ aWriterString ].
	end := 9.
	[ end <= aWriterString size and: [ (aWriterString at: end) isDigit ] ] whileTrue: [ end := end + 1 ].
	^ aWriterString copyFrom: 1 to: end - 1
]

{ #category : #requests }
SourcesWriter >> poll [
	"Poll every file of the directory against its base (ADR-035 K.8): each that differs is cut into chunks, compared with the image and its changes on disk published; answers divergedFiles."
	^ self pollPaths: nil
]

{ #category : #requests }
SourcesWriter >> pollForCall [
	"The MCP endpoint's poll before each call (ADR-035 K.8): poll, and answer { how many changes on disk it published. the number of its walk over the files, or nil }. The endpoint settles the notifier when there are any, so that they head the reply of the call that found them, and gives the walk to the comparison with the unit (SystemJournal compareByWalk:), which needs none of its own then."
	| before |
	before := published.
	walk := nil.
	self look: nil.
	^ { published - before. walk } asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> pollIfDue [
	"A connected tab's poll (ADR-035 K.8; ToolSession's pump sends it one-way): poll, unless one ran within pollIntervalMillis. Answers nil."
	| now |
	now := SystemClock monotonicMillis.
	(lastPoll notNil and: [ now - lastPoll < self class pollIntervalMillis ]) ifTrue: [ ^ nil ].
	self poll.
	^ nil
]

{ #category : #requests }
SourcesWriter >> pollPaths: somePathsOrNil [
	"Poll the files somePathsOrNil names, or every one (look:), and answer all that differ (divergedFiles)."
	self look: somePathsOrNil.
	^ self divergedFiles
]

{ #category : #'disk changes' }
SourcesWriter >> look: somePathsOrNil [
	"Poll the files somePathsOrNil names — paths relative to the directory, Package/File —, or every file when nil, in two steps (the review of slice WS-MV5, M2): the host's hashes of the files that differ from their bases first (sourcesDiverged without texts); then the texts of those I have not compared at the same file's hash, base's hash and code-modification epoch — the image's code unchanged; a package.st since slice WS-K45 at the same state of its package's record instead (comparisonKeyOf:epoch:), since a record's changes advance no epoch —, which the host hands over within its bounds (a few files and bytes a poll, the rest deferred to the next poll), each compared with the image (take:). A file compared before is not compared again; one asked about that no longer differs is forgotten (forget:). A host that cannot be asked — no sources root granted — leaves everything as it was. A list longer than the host takes is asked for in portions (portionsOf:): one without an answer leaves everything as it was in the first step, and its files to the next poll in the second."
	| lights seen wanted epoch gone manyGone |
	lights := (self portionsOf: somePathsOrNil) collect: [ :portion | self answerTo: portion texts: false ].
	(lights includes: nil) ifTrue: [ ^ self ].
	somePathsOrNil isNil ifTrue: [
		lastPoll := SystemClock monotonicMillis.
		walk := lights last at: 'walk' ifAbsent: [ nil ] ].
	"Since slice WS-MV10 the floor is read again at every poll: a take-over opens it (floorFrom:)."
	self floorFrom: lights last.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	seen := Set new.
	wanted := OrderedCollection new.
	lights do: [ :light | (light at: 'files' ifAbsent: [ #() ]) do: [ :file |
		((file isKindOf: Dictionary) and: [ (file at: 'path' ifAbsent: [ nil ]) isKindOf: String ]) ifTrue: [ | entry |
			seen add: (file at: 'path').
			self number: (file at: 'path') hash: (file at: 'hash' ifAbsent: [ nil ]).
			directories add: (self packageOfPath: (file at: 'path')).
			entry := diverged at: (file at: 'path') ifAbsent: [ nil ].
			(entry notNil
				and: [ (entry at: 1) = (file at: 'hash' ifAbsent: [ nil ])
				and: [ (entry at: 3) = (file at: 'baseHash' ifAbsent: [ nil ])
				and: [ (entry at: 4) = (self comparisonKeyOf: (file at: 'path') epoch: epoch) ] ] ])
					ifFalse: [ wanted add: (file at: 'path') ] ] ] ].
	many := serials size > self class manyFiles.
	wanted isEmpty ifFalse: [ (self portionsOf: wanted asArray) do: [ :portion | | full |
		full := self answerTo: portion texts: true.
		full isNil ifFalse: [
			(full at: 'files' ifAbsent: [ #() ]) do: [ :file |
				((file isKindOf: Dictionary) and: [ (file at: 'path' ifAbsent: [ nil ]) isKindOf: String ]) ifTrue: [
					self take: file epoch: (self comparisonKeyOf: (file at: 'path') epoch: epoch) ] ] ] ] ].
	"Nearly always nothing differs, and a class's paths are two for each package."
	gone := (somePathsOrNil isNil
		ifTrue: [ diverged keys asArray ]
		ifFalse: [ (diverged isEmpty and: [ announced isEmpty ]) ifTrue: [ #() ] ifFalse: [ somePathsOrNil ] ]) reject: [ :path | seen includes: path ].
	manyGone := (gone count: [ :path | diverged includesKey: path ]) > self class manyFiles.
	gone do: [ :path | self forgetReturned: path many: manyGone ]
]

{ #category : #constants }
SourcesWriter class >> manyFiles [
	"How many files may differ on disk before they count as many changed at once, a branch switched in git: a workspace of Claude's is told of each change in fewer, and of more in one notice. So it is with more changes than that in one file."
	^ 30
]

{ #category : #'disk changes' }
SourcesWriter >> number: aPath hash: aHashOrNil [
	"Number each difference of a file from its base as the poll finds it, in the order of time (filesOnDisk): another hash is another difference, and so is the same one after the file was at its base in between (forget:)."
	| known |
	known := serials at: aPath ifAbsent: [ nil ].
	(known notNil and: [ (known at: 1) = aHashOrNil ]) ifTrue: [ ^ self ].
	lastSerial := lastSerial + 1.
	serials at: aPath put: { aHashOrNil. lastSerial }.
	returns removeKey: aPath ifAbsent: [ nil ]
]

{ #category : #requests }
SourcesWriter >> filesOnDisk [
	"{ last. differing. returned }, as the last polls found the files: last the number of the latest event; differing { path. number } for each file that differs from its base, compared with the image already or not; returned { path. number of the difference. number of the
	return } for each that came back to its base on its own. With them the endpoint tells a workspace of many at once what it hasn't been told yet."
	^ {
		lastSerial.
		(serials keys asArray sorted collect: [ :path | { path. (serials at: path) at: 2 } asReadOnlyCopy ]) asReadOnlyCopy.
		(returns keys asArray sorted collect: [ :path | ({ path }, (returns at: path)) asReadOnlyCopy ]) asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> answerTo: somePathsOrNil texts: aBoolean [
	"The host's answer to a poll of the files somePathsOrNil names, every one when nil (SystemSources diverged:texts:), or nil when it has none."
	| answer |
	answer := [ Json parse: (self host diverged: somePathsOrNil texts: aBoolean) ] on: Error do: [ :error | error return: nil ].
	^ (answer isKindOf: Dictionary) ifTrue: [ answer ] ifFalse: [ nil ]
]

{ #category : #'disk changes' }
SourcesWriter >> portionsOf: somePathsOrNil [
	"The lists by which a poll asks for somePathsOrNil: the one, or as many as it takes with at most pathsAtOnce paths each, in the order in which the host answers one list."
	| most sorted |
	most := self host pathsAtOnce.
	(somePathsOrNil isNil or: [ somePathsOrNil size <= most ]) ifTrue: [ ^ { somePathsOrNil ifNotNil: [ :paths | paths asReadOnlyCopy ] } ].
	sorted := somePathsOrNil asArray sorted: [ :a :b | a <= b ].
	^ ((1 to: sorted size by: most) collect: [ :start |
		(sorted copyFrom: start to: (start + most - 1 min: sorted size)) asReadOnlyCopy ]) asArray
]

{ #category : #'disk changes' }
SourcesWriter >> comparisonKeyOf: aPath epoch: anEpoch [
	"What a file's comparison with the image was made at, beside its hashes (pollPaths:): the code-modification epoch for a class or extension file; for a package.st the state of its package's record as the manager's turn compares it (PackageManager stateTextOf:; the review of slice WS-K45, 2), since a record's changes advance no epoch — so that a package.st is compared again once its record changed, and not at every poll, which would have taken the host's few texts a poll from the other files for good."
	| slash |
	(aPath endsWith: '/package.st') ifFalse: [ ^ anEpoch ].
	slash := aPath indexOf: $/.
	^ [ PackageManager stateTextOf: 'package ', (aPath copyFrom: 1 to: slash - 1) ] on: Error do: [ :error | error return: anEpoch ]
]

{ #category : #requests }
SourcesWriter >> divergedFiles [
	"What differs on disk, as I last polled it: a read-only Array of { path. hash. targets }, paths in order — hash the file's SHA-256 now (nil when it is gone), targets as targetsOfFile:base:disk: answers them —, data that crosses to the asking session."
	^ ((diverged keys asArray sorted: [ :a :b | a <= b ]) collect: [ :path | | entry |
		entry := diverged at: path.
		{ path. entry at: 1. entry at: 2 } asReadOnlyCopy ]) asReadOnlyCopy
]

{ #category : #constants }
SourcesWriter class >> textsAtOnce [
	"How many files' texts I ask the host for at once: as many as it hands over in a poll (sources.rs, POLL_TEXT_FILES)."
	^ 16
]

{ #category : #'disk changes' }
SourcesWriter >> uncomparedAmong: somePathsOrNil [
	"Of somePathsOrNil, every file when nil, those that differ from their bases and were not compared with the image as it is now, in order: a poll hadn't come to them, or the image's code has changed since (comparisonKeyOf:epoch:)."
	| epoch |
	epoch := RuntimeDiagnostics codeModificationEpoch.
	^ ((somePathsOrNil ifNil: [ diverged keys ]) select: [ :path | self isUncompared: path epoch: epoch ]) asArray sorted: [ :a :b | a <= b ]
]

{ #category : #'disk changes' }
SourcesWriter >> isUncompared: aPath epoch: anEpoch [
	^ (diverged at: aPath ifAbsent: [ nil ]) ifNil: [ false ] ifNotNil: [ :entry | (entry at: 4) ~= (self comparisonKeyOf: aPath epoch: anEpoch) ]
]

{ #category : #requests }
SourcesWriter >> compareNext: somePathsOrNil [
	"Compare the next files of uncomparedAmong: with the image, ten times textsAtOnce at most, and answer how many are left. A poll compares only the first few; whoever takes files in, or shows them, asks me until all are compared, and I serve
	others in between."
	| waiting |
	(self isPlain: somePathsOrNil) ifFalse: [ ^ 0 ].
	waiting := self uncomparedAmong: somePathsOrNil.
	self compare: (waiting first: (waiting size min: self class textsAtOnce * 10)).
	^ (self uncomparedAmong: somePathsOrNil) size
]

{ #category : #'disk changes' }
SourcesWriter >> compareAll: somePaths [
	"compareNext: until all of somePaths are compared, or the host hands over none any more."
	| var left var now |
	left := (self uncomparedAmong: somePaths) size.
	[ left > 0 ] whileTrue: [
		now := self compareNext: somePaths.
		left := now < left ifTrue: [ now ] ifFalse: [ 0 ] ]
]

{ #category : #'disk changes' }
SourcesWriter >> compare: somePaths [
	"Ask the host for the texts of somePaths, textsAtOnce at a time, and compare each with the image (take:epoch:). One that is at its base by now has come back."
	| epoch |
	epoch := RuntimeDiagnostics codeModificationEpoch.
	1 to: somePaths size by: self class textsAtOnce do: [ :start | | paths answer seen |
		paths := (somePaths copyFrom: start to: (start + self class textsAtOnce - 1 min: somePaths size)) asArray asReadOnlyCopy.
		answer := self answerTo: paths texts: true.
		answer isNil ifTrue: [ ^ self ].
		seen := Set new.
		(answer at: 'files' ifAbsent: [ #() ]) do: [ :file |
			((file isKindOf: Dictionary) and: [ (file at: 'path' ifAbsent: [ nil ]) isKindOf: String ]) ifTrue: [
				seen add: (file at: 'path').
				self number: (file at: 'path') hash: (file at: 'hash' ifAbsent: [ nil ]).
				self take: file epoch: (self comparisonKeyOf: (file at: 'path') epoch: epoch) ] ].
		paths do: [ :path | (seen includes: path) ifFalse: [ self forgetReturned: path many: false ] ] ]
]

{ #category : #requests }
SourcesWriter >> divergedAmong: somePathsOrNil [
	"Of somePathsOrNil, every file when nil, those that differ, as they were last polled and compared (divergedFiles' form)."
	| wanted |
	(self isPlain: somePathsOrNil) ifFalse: [ ^ #() ].
	somePathsOrNil isNil ifTrue: [ ^ self divergedFiles ].
	wanted := somePathsOrNil asSet.
	^ (self divergedFiles select: [ :entry | wanted includes: (entry at: 1) ]) asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> diskChangesOf: somePathsOrNil [
	"code.diskChanges and code.loadFromDisk (ToolSession; ADR-035 K.8): the files somePathsOrNil names — every file when nil — polled now, and what of them differs (divergedFiles' form)."
	(self isPlain: somePathsOrNil) ifFalse: [ ^ #() ].
	self look: somePathsOrNil.
	^ self divergedAmong: somePathsOrNil
]

{ #category : #requests }
SourcesWriter >> refusalForTargets: someTargets [
	"The check a session makes before a code change (ADR-035 K.7, K.8; slice WS-MV5): nil when the change may go on; { #readOnly. text } in a process that serves the project read-only (K6 (b)); { #conflict. paths. text } when a file of someTargets — { #class. name }: its class file and every extension file of it; { #package. name }: its package.st — changed on disk since the image read or wrote it, polled now: a write of such a target waits until the file is taken in (Load from disk…, adopt_changes) or is the image's again."
	| paths changed |
	(self isPlain: someTargets) ifFalse: [ ^ { #readOnly. 'the sources writer takes plain data alone: nothing was changed' } asReadOnlyCopy ].
	self readOnly ifNotNil: [ :writer |
		^ { #readOnly. 'this process serves the project read-only: ', writer, ' writes it; nothing was changed' } asReadOnlyCopy ].
	paths := OrderedCollection new.
	"Two for each package: so a target comes once, and its paths are gone through only where a file differs."
	(self eachOnce: someTargets) do: [ :target | paths addAll: (self pathsOfTarget: target) ].
	paths isEmpty ifTrue: [ ^ nil ].
	self look: paths asArray.
	diverged isEmpty ifTrue: [ ^ nil ].
	changed := (paths select: [ :path | diverged includesKey: path ]) asArray.
	changed isEmpty ifTrue: [ ^ nil ].
	^ { #conflict. changed asReadOnlyCopy. self textOfConflict: changed } asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> eachOnce: someTargets [
	"someTargets in their order without those that name the files of one before them."
	| seen |
	seen := Set new.
	^ someTargets select: [ :each | | word |
		word := ((each at: 1) == #package ifTrue: [ 'package ' ] ifFalse: [ 'class ' ]), (each at: 2) asString.
		(seen includes: word) ifTrue: [ false ] ifFalse: [ seen add: word. true ] ]
]

{ #category : #'disk changes' }
SourcesWriter >> pathsOfTarget: aTarget [
	"The files a target is written to: { #class. name } its class file and its extension files in every package directory it may be in, { #package. name } the package's package.st."
	| name packages |
	name := (aTarget at: 2) asString.
	(aTarget at: 1) == #package ifTrue: [ ^ { name, '/package.st' } ].
	packages := self packageDirectories.
	^ (packages collect: [ :package | package, '/', name, '.class.st' ]), (packages collect: [ :package | package, '/', name, '.extension.st' ])
]

{ #category : #'disk changes' }
SourcesWriter >> packageDirectories [
	"The package directories a class's files may be in: every package PackageManager knows, the application's (ADR-035 B.4), and those of the files a poll found differing (directories), in order. Every save
	asks, so the answer is kept (packageFolders, with what it was made from) until one of the three has changed: the registry and I make a new Array then, and directories only grows."
	| registered known names folders |
	registered := PackageManager packageNames.
	(packageFolders notNil and: [ (packageFolders at: 1) == registered
		and: [ (packageFolders at: 2) == application and: [ (packageFolders at: 3) = directories size ] ] ])
			ifTrue: [ ^ packageFolders at: 4 ].
	"Sorted already, and nearly always all of them: with 245 packages sorting takes longer than all else before a save."
	known := registered collect: [ :each | each asString ].
	names := Set new.
	application isNil ifFalse: [ application do: [ :each | names add: each asString ] ].
	names addAll: directories.
	known do: [ :each | names remove: each ifAbsent: [ nil ] ].
	folders := names isEmpty ifTrue: [ known asArray ] ifFalse: [ (known asArray, names asArray) sorted: [ :a :b | a <= b ] ].
	packageFolders := { registered. application. directories size. folders }.
	^ folders
]

{ #category : #'disk changes' }
SourcesWriter >> packageOfPath: aPath [
	"The package directory of a path relative to the directory, Package/File."
	| slash |
	slash := aPath indexOf: $/.
	slash = 0 ifTrue: [ ^ aPath ].
	^ aPath copyFrom: 1 to: slash - 1
]

{ #category : #'disk changes' }
SourcesWriter >> textOfConflict: somePaths [
	"The refusal of a change whose files changed on disk: which, what of them differs, and the ways on. ADR-035 K.7."
	| text |
	text := StringBuilder new.
	somePaths do: [ :path | | entry |
		entry := diverged at: path.
		text size = 0 ifFalse: [ text nextPutAll: '; ' ].
		text nextPutAll: path; nextPutAll: ' ('.
		(entry at: 2) isEmpty ifTrue: [ text nextPutAll: 'not compared yet' ].
		(entry at: 2) do: [ :target |
			text nextPutAll: (((target at: 2) == #file and: [ (target at: 9) notNil ]) ifTrue: [ 'no build takes it: ', (target at: 9) ] ifFalse: [ target at: 1 ]) ] separatedBy: [ text nextPutAll: ', ' ].
		text nextPutAll: ')' ].
	^ text contents, ' changed on disk since the image read or wrote ', (somePaths size = 1 ifTrue: [ 'it' ] ifFalse: [ 'them' ]), ' (a hand edit, a checkout, another process) and is never overwritten; nothing was changed: take the file''s version in first — Load from disk… in the browser, adopt_changes over MCP —, or make the file the image''s again'
]

{ #category : #'disk changes' }
SourcesWriter >> forget: aPath [
	"aPath no longer differs from its base: it is listed no more, and a later change of it is announced afresh."
	diverged removeKey: aPath ifAbsent: [ nil ].
	announced removeKey: aPath ifAbsent: [ nil ].
	serials removeKey: aPath ifAbsent: [ nil ]
]

{ #category : #'disk changes' }
SourcesWriter >> forgetReturned: aPath many: aBoolean [
	"aPath, one of many at once with aBoolean, is its base's bytes again on its own — a hand edit undone, a checkout back (the review of slice WS-K45, 6; since WS-MV5 such a return published nothing, so that a page's bar of files changed on disk kept naming the file): forgotten, and each target I had announced published once more as a change on disk, its disk version now the base's, so that the views and workspaces told of the change hear that it went — since slice WS-K45b marked returned (SystemChange >> isReturned), so that a notice reads back to what the image last read or wrote rather than another change on disk, and a file the poll could not read (a #file target) announced too, its version unknown. A file taken in is forgotten by forget: alone (adopted:hash:keep:taken:), its versions the image's."
	| entry |
	entry := diverged at: aPath ifAbsent: [ nil ].
	(entry notNil and: [ announced includesKey: aPath ]) ifTrue: [
		(entry at: 2) do: [ :target |
			published := published + 1.
			SystemChangeNotifier notify: (self changeOfTarget: (self returnOf: target) in: aPath mark: ((aBoolean or: [ (entry at: 2) size > self class manyFiles ]) ifTrue: [ #returnedOfMany ] ifFalse: [ #returned ])) ] ].
	"Kept until the file differs again, so that a load naming it says it came back (returnedOf:; the review of slice WS-K45b, 2)."
	entry isNil ifFalse: [
		returned add: aPath.
		(serials at: aPath ifAbsent: [ nil ]) ifNotNil: [ :difference |
			lastSerial := lastSerial + 1.
			returns at: aPath put: { difference at: 2. lastSerial } ] ].
	self forget: aPath.
	entry isNil ifFalse: [ self writeOwedIn: aPath ]
]

{ #category : #requests }
SourcesWriter >> returnedOf: somePaths [
	"Of somePaths, those back at their bases on their own since they last differed (forgetReturned:; the review of slice WS-K45b, 2), a read-only Array: what code.loadFromDisk answers returned rather than inSync — a file that never differed, or whose differences the image took in or caught up with, is not among them."
	(self isPlain: somePaths) ifFalse: [ ^ #() ].
	^ (somePaths select: [ :each | returned includes: each ]) asArray asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> returnOf: aTarget [
	"aTarget as its file holds it once returned to its base: the base's version on disk, its category unknown; for a file the poll could not read (#file, whose tenth part is the file's hash) no version."
	(aTarget at: 2) == #file ifTrue: [ ^ ((aTarget copyFrom: 1 to: 6), { nil. nil. nil. aTarget at: 10 }) asReadOnlyCopy ].
	^ ((aTarget copyFrom: 1 to: 6), { aTarget at: 10. nil }, (aTarget copyFrom: 9 to: 10)) asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> take: aFile epoch: anEpoch [
	"One file the host answered with its texts as differing from its base — { path, hash, baseHash, base, disk }, { path, hash, baseHash, deferred } or { path, hash, unread } —, and with the problem that a build has with it, where it takes no such file (mt_syntax's check_file): that one differs as a whole, whatever of it the image has too. Else its targets (targetsOfFile:base:disk:), kept with the hashes and anEpoch they were compared at (for a package.st its record's state, comparisonKeyOf:epoch:); with none it differs in form alone, or the image has caught up with it: what is on disk is its base from now on, and what the journal expects, and nobody is asked (adopt:hash:); else it is listed and each target's new disk version announced (announce:in:). A deferred file is listed, its targets not yet known, and compared at a later poll."
	| path hash baseHash targets var known |
	path := aFile at: 'path'.
	hash := aFile at: 'hash' ifAbsent: [ nil ].
	baseHash := aFile at: 'baseHash' ifAbsent: [ nil ].
	(aFile at: 'deferred' ifAbsent: [ false ]) == true ifTrue: [
		"What an earlier comparison found is of another version of the file, or of its base: nobody knows what differs now."
		known := diverged at: path ifAbsent: [ nil ].
		(known notNil and: [ (known at: 1) = hash and: [ (known at: 3) = baseHash ] ]) ifFalse: [
			diverged at: path put: { hash. #(). baseHash. nil } asReadOnlyCopy ].
		^ self ].
	targets := ((aFile at: 'unread' ifAbsent: [ false ]) == true or: [ aFile includesKey: 'problem' ])
		ifTrue: [ { self unreadTargetOf: path hash: hash problem: (aFile at: 'problem' ifAbsent: [ nil ]) } ]
		ifFalse: [
			"A text that does not read as Tonel is the whole file's target with the file's hash (slice WS-K45b): without it the target's version was nil, as no announcement's, and it was never announced."
			(self targetsOfFile: path base: (aFile at: 'base' ifAbsent: [ nil ]) disk: (aFile at: 'disk' ifAbsent: [ nil ])) collect: [ :target |
				((target at: 2) == #file and: [ (target at: 10) isNil ]) ifTrue: [ self unreadTargetOf: path hash: hash ] ifFalse: [ target ] ] ].
	targets isEmpty ifTrue: [
		(self adopt: path hash: hash) ifTrue: [
			"No poll names it any more: a class's file that went to another folder is looked for here (classFilesOf:)."
			(path endsWith: '.class.st') ifTrue: [ likeImage add: path ].
			self forget: path ].
		^ self ].
	diverged at: path put: { hash. targets asArray asReadOnlyCopy. baseHash. anEpoch } asReadOnlyCopy.
	returned remove: path ifAbsent: [ nil ].
	self announce: targets in: path
]

{ #category : #'disk changes' }
SourcesWriter >> adopt: aPath hash: aHashOrNil [
	"Make aPath's bytes now — whose SHA-256 is aHashOrNil, nil for a file that is gone — its base, and under the change journal what the rewind's detection expects (J.7): a session took the file in, or a comparison found that the image has what it says. Answers whether the host took it, which it does not when the file changed again."
	^ [ self host adopt: aPath hash: (aHashOrNil ifNil: [ 'absent' ]) ] on: Error do: [ :error | error return: false ]
]

{ #category : #'disk changes' }
SourcesWriter >> announce: someTargets in: aPath [
	"Publish each target of aPath whose disk version I have not announced yet as a change on disk (ADR-035 K.8: the writer disk; changeOfTarget:in:), so that the dependency registry notifies what registered it; a target no longer among someTargets is forgotten."
	| known now crowd |
	known := announced at: aPath ifAbsent: [ Dictionary new ].
	crowd := many or: [ someTargets size > self class manyFiles ].
	now := Dictionary new.
	someTargets do: [ :target | | key version |
		key := target at: 1.
		version := (target at: 2) == #file
			ifTrue: [ target at: 10 ]
			ifFalse: [ (target at: 7) ifNil: [ #removed ] ].
		now at: key put: version.
		(known at: key ifAbsent: [ nil ]) = version ifFalse: [
			published := published + 1.
			SystemChangeNotifier notify: (self changeOfTarget: target in: aPath many: crowd) ] ].
	announced at: aPath put: now
]

{ #category : #'disk changes' }
SourcesWriter >> changeOfTarget: aTarget in: aPath many: aBoolean [
	"The record of a change on disk of aTarget (SystemChange onDisk:…, the writer disk): its kind, class, side, selector, package, the disk's text and category, and the image's text; marked where the file couldn't be read, and where with aBoolean many changed at once."
	^ self changeOfTarget: aTarget in: aPath mark: ((aTarget at: 2) == #file
		ifTrue: [ aBoolean ifTrue: [ #unreadOfMany ] ifFalse: [ #unread ] ]
		ifFalse: [ aBoolean ifTrue: [ #many ] ifFalse: [ nil ] ])
]

{ #category : #'disk changes' }
SourcesWriter >> changeOfTarget: aTarget in: aPath mark: aMarkOrNil [
	"As changeOfTarget:in:many:, with one of SystemChange's diskMarks, or nil (slice WS-K45b; its review, 1)."
	| kind diskKind |
	kind := aTarget at: 2.
	diskKind := kind == #method
		ifTrue: [ #methodOnDisk ]
		ifFalse: [
			(kind == #package or: [ kind == #file and: [ aPath endsWith: '/package.st' ] ])
				ifTrue: [ #packageOnDisk ]
				ifFalse: [ #classOnDisk ] ].
	^ SystemChange
		onDisk: diskKind
		className: (aTarget at: 3)
		side: (aTarget at: 4)
		selector: (aTarget at: 5)
		package: (self packageOfPath: aPath)
		source: (aTarget at: 7)
		category: (aTarget at: 8)
		imageSource: (aTarget at: 9)
		mark: aMarkOrNil
]

{ #category : #'disk changes' }
SourcesWriter >> unreadTargetOf: aPath hash: aHashOrNil [
	^ self unreadTargetOf: aPath hash: aHashOrNil problem: nil
]

{ #category : #'disk changes' }
SourcesWriter >> unreadTargetOf: aPath hash: aHashOrNil problem: aStringOrNil [
	"The one target of a file the poll could not hand me — past its limit, no UTF-8 text, no Tonel — or that a build refuses, in aStringOrNil's words: the whole file, its class or package named. Nothing of it comes in."
	| var name |
	name := aPath copyFrom: (aPath indexOf: $/) + 1 to: aPath size.
	(name endsWith: '.class.st') ifTrue: [ name := name copyFrom: 1 to: name size - 9 ].
	(name endsWith: '.extension.st') ifTrue: [ name := name copyFrom: 1 to: name size - 13 ].
	name = 'package.st' ifTrue: [ name := self packageOfPath: aPath ].
	^ { 'file ', aPath. #file. name. nil. nil. #disk. nil. nil. aStringOrNil. aHashOrNil } asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> targetsOfFile: aPath base: aBaseTextOrNil disk: aDiskTextOrNil [
	"What of the file aPath differs on disk (ADR-035 K.8): its base's text and the disk's — nil for no file — cut into chunks and compared with what the image holds, target by target. Each target a read-only Array: { key. kind. class. side. selector. state. disk. category. image. base } — key its words (Shape >> area, Shape class >> new, class Shape, package Shapes), kind #method, #class (the header: the comment and the definition) or #package (package.st), state #disk when the image still holds the base's version and #both when the image changed it too, disk, image and base the three versions (a method's source, a header, a package's record; nil where there is none), category the method's on disk. A target whose disk version is the base's, or the image's, is none."
	| slash package name |
	slash := aPath indexOf: $/.
	slash = 0 ifTrue: [ ^ #() ].
	package := aPath copyFrom: 1 to: slash - 1.
	name := aPath copyFrom: slash + 1 to: aPath size.
	name = 'package.st' ifTrue: [ ^ self packageTargetsOf: package base: aBaseTextOrNil disk: aDiskTextOrNil ].
	(name endsWith: '.class.st') ifTrue: [
		^ self classTargetsOf: (name copyFrom: 1 to: name size - 9) kind: #class package: package base: aBaseTextOrNil disk: aDiskTextOrNil path: aPath ].
	(name endsWith: '.extension.st') ifTrue: [
		^ self classTargetsOf: (name copyFrom: 1 to: name size - 13) kind: #extension package: package base: aBaseTextOrNil disk: aDiskTextOrNil path: aPath ].
	^ #()
]

{ #category : #'disk changes' }
SourcesWriter >> classTargetsOf: aClassName kind: aKind package: aPackageName base: aBaseTextOrNil disk: aDiskTextOrNil path: aPath [
	"The targets of a class file (aKind #class: its header and its methods) or of an extension file (#extension: its methods) that differ on disk (targetsOfFile:base:disk:), in time linear in the files' chunks (the review of slice WS-MV5, M2): the base's and the disk's chunks and the image's methods filed by their keys, side and selector, once, and each key compared once."
	| baseBytes diskBytes baseSplit diskSplit var class baseChunks diskChunks methods targets keys |
	baseBytes := aBaseTextOrNil ifNotNil: [ :text | text utf8Encoded ].
	diskBytes := aDiskTextOrNil ifNotNil: [ :text | text utf8Encoded ].
	baseSplit := baseBytes ifNotNil: [ :bytes | self chunksOf: bytes ].
	diskSplit := diskBytes ifNotNil: [ :bytes | self chunksOf: bytes ].
	((baseBytes notNil and: [ baseSplit isNil ]) or: [ diskBytes notNil and: [ diskSplit isNil ] ])
		ifTrue: [ ^ { self unreadTargetOf: aPath hash: nil } ].
	class := self boundClassNamed: aClassName.
	"The class went to another package, and its file is gone from here: nothing of it is missing."
	(aKind == #class and: [ class ~~ nil and: [ diskBytes isNil and: [ (self is: class in: (self packageOfFolder: aPackageName)) not ] ] ]) ifTrue: [ class := nil ].
	methods := self methodsByKeyOf: (class == nil ifTrue: [ #() ] ifFalse: [ self methodsOf: class kind: aKind package: aPackageName ]).
	targets := OrderedCollection new.
	aKind == #class ifTrue: [
		(self headerTargetOf: class named: aClassName folder: aPackageName base: baseBytes split: baseSplit disk: diskBytes split: diskSplit)
			ifNotNil: [ :target | targets add: target ] ].
	baseChunks := self chunksByKeyOf: baseSplit.
	diskChunks := self chunksByKeyOf: diskSplit.
	keys := OrderedCollection new.
	{ baseSplit. diskSplit } do: [ :split |
		split isNil ifFalse: [
			(split at: 2) do: [ :chunk | | word |
				word := self wordOfKey: { chunk at: 4. chunk at: 5 }.
				((baseChunks at: word ifAbsent: [ nil ]) == chunk or: [ (diskChunks at: word ifAbsent: [ nil ]) == chunk and: [ (baseChunks includesKey: word) not ] ])
					ifTrue: [ keys add: { word. { chunk at: 4. chunk at: 5 } } ] ] ] ].
	keys do: [ :pair | | word key baseChunk diskChunk baseText diskText var image |
		compareSteps := compareSteps + 1.
		word := pair at: 1.
		key := pair at: 2.
		baseChunk := baseChunks at: word ifAbsent: [ nil ].
		diskChunk := diskChunks at: word ifAbsent: [ nil ].
		baseText := baseChunk ifNotNil: [ :chunk | baseBytes decodeUtf8From: (chunk at: 1) to: (chunk at: 3) ].
		diskText := diskChunk ifNotNil: [ :chunk | diskBytes decodeUtf8From: (chunk at: 1) to: (chunk at: 3) ].
		(baseText = diskText or: [ baseChunk notNil and: [ diskChunk notNil and: [ self chunk: baseChunk of: baseBytes saysTheSameAs: diskChunk of: diskBytes ] ] ]) ifFalse: [
			(diskChunk isNil or: [ self isRead: diskChunk of: diskBytes ]) ifFalse: [ ^ { self unreadTargetOf: aPath hash: nil } ].
			image := methods at: word ifAbsent: [ nil ].
			(diskChunk isNil
				ifTrue: [ image isNil ]
				ifFalse: [ image notNil and: [ self chunk: diskChunk of: diskBytes holds: image ] ])
				ifFalse: [ | changed |
					changed := baseChunk isNil
						ifTrue: [ image notNil ]
						ifFalse: [ image isNil or: [ (self chunk: baseChunk of: baseBytes holds: image) not ] ].
					targets add: {
						aClassName, ((key at: 1) == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', (key at: 2) asString.
						#method.
						aClassName.
						key at: 1.
						key at: 2.
						changed ifTrue: [ #both ] ifFalse: [ #disk ].
						diskChunk ifNotNil: [ :chunk | self sourceOfChunk: chunk of: diskBytes ].
						diskChunk ifNotNil: [ :chunk | self categoryOfChunk: chunk of: diskBytes ].
						image ifNotNil: [ :method | method sourceCode ].
						baseChunk ifNotNil: [ :chunk | self sourceOfChunk: chunk of: baseBytes ] } asReadOnlyCopy ] ] ].
	^ targets asArray
]

{ #category : #'disk changes' }
SourcesWriter >> chunksByKeyOf: aSplitOrNil [
	"The chunks of aSplitOrNil (chunksOf:'s answer) filed by their keys' words (wordOfKey:), the first of a key kept; empty for nil. One step a chunk."
	| chunks |
	chunks := Dictionary new.
	aSplitOrNil isNil ifTrue: [ ^ chunks ].
	(aSplitOrNil at: 2) do: [ :chunk | | word |
		compareSteps := compareSteps + 1.
		word := self wordOfKey: { chunk at: 4. chunk at: 5 }.
		(chunks includesKey: word) ifFalse: [ chunks at: word put: chunk ] ].
	^ chunks
]

{ #category : #'disk changes' }
SourcesWriter >> wordOfKey: aKey [
	"A method's { side. selector } as one String, a dictionary's key: 'instance area', 'class new'."
	^ (aKey at: 1) asString, ' ', (aKey at: 2) asString
]

{ #category : #'disk changes' }
SourcesWriter >> header: aString says: anotherString in: aPackageName [
	"Whether the image's header aString and a file's anotherString, each with its comment, define the same class: by their text, or else as the reader has them (ClassDefinition >> saysTheSameAs:). Compared by the text alone, a header that somebody had written in another form than the image's never counted as
	taken in. #tag and #package, which other Smalltalks write, say nothing to the builder, which goes by the folder. One that names another package than aPackageName, the folder's, is a difference all the same, so that somebody is told (ToolSession >> wrongPackagesIn:taken:). So is a key that nobody knows, since it may be one misspelled."
	| mine theirs package |
	mine := [ ClassDefinitionReader read: aString ] on: Error do: [ :error | ^ false ].
	theirs := [ ClassDefinitionReader read: anotherString ] on: Error do: [ :error | ^ false ].
	package := theirs extraAt: #package.
	(package isNil or: [ package asString = aPackageName asString ]) ifFalse: [ ^ false ].
	^ mine saysTheSameAs: theirs leavingOut: #(#package #tag)
]

{ #category : #'disk changes' }
SourcesWriter >> headerTargetOf: aClassOrNil named: aClassName folder: aFolderName base: baseBytes split: baseSplit disk: diskBytes split: diskSplit [
	"The class file's header — its comment and definition — as a target when it differs on disk (targetsOfFile:base:disk:), or nil. The image's version is its rendering (headerOf:replacing:); and two headers are the same where they say the same (header:says:in:): another order, or a category written as a Symbol, is no change. Nor is another form of what the file said before, whatever the image has by now.
	The folder is a part of what the file says: a class whose file is in another package's folder now is in that package, whatever its header has."
	| baseHeader diskHeader image changed place |
	baseHeader := baseSplit ifNotNil: [ :split | baseBytes decodeUtf8From: 1 to: (split at: 1) ].
	diskHeader := diskSplit ifNotNil: [ :split | diskBytes decodeUtf8From: 1 to: (split at: 1) ].
	baseHeader = diskHeader ifTrue: [ ^ nil ].
	place := self packageOfFolder: aFolderName.
	(baseHeader notNil and: [ diskHeader notNil and: [ self header: baseHeader saysTheSameAs: diskHeader ] ]) ifTrue: [ ^ nil ].
	image := aClassOrNil == nil ifTrue: [ nil ] ifFalse: [ self headerOf: aClassOrNil replacing: (diskHeader ifNil: [ baseHeader ifNil: [ '' ] ]) ].
	(diskHeader isNil
		ifTrue: [ image isNil ]
		ifFalse: [ image notNil and: [ (self is: aClassOrNil in: place) and: [ self header: image says: diskHeader in: place ] ] ]) ifTrue: [ ^ nil ].
	changed := baseHeader isNil
		ifTrue: [ image notNil ]
		ifFalse: [ aClassOrNil == nil or: [ (self header: (self headerOf: aClassOrNil replacing: baseHeader) says: baseHeader in: place) not ] ].
	^ { 'class ', aClassName. #class. aClassName. nil. nil. (changed ifTrue: [ #both ] ifFalse: [ #disk ]). diskHeader. nil. image. baseHeader } asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> header: aString saysTheSameAs: anotherString [
	"Whether two versions of a file's header say the same, whatever they say: what somebody was told when the file came in, such as a #package that isn't the folder's, is said once."
	^ [ (ClassDefinitionReader read: aString) saysTheSameAs: (ClassDefinitionReader read: anotherString) ] on: Error do: [ :error | error return: false ]
]

{ #category : #'disk changes' }
SourcesWriter >> is: aClass in: aPackageName [
	"Whether aClass is in the package aPackageName; one that an evaluation made in no package is wherever its file is."
	^ [ :package | package isNil or: [ package asString = aPackageName ] ] value: (Behavior packageOf: aClass)
]

{ #category : #'disk changes' }
SourcesWriter >> packageOfFolder: aFolderName [
	"The name of the package whose folder this is, as the builder has it: the folder's name, and where the image has no such package the one that the folder's package.st gives."
	(PackageManager includesPackage: aFolderName asSymbol) ifTrue: [ ^ aFolderName ].
	^ (self packageInFolder: aFolderName) ifNil: [ aFolderName ]
]

{ #category : #'disk changes' }
SourcesWriter >> packageTargetsOf: aPackageName base: aBaseTextOrNil disk: aDiskTextOrNil [
	"package.st as a target when it differs on disk from its base and from the image's record rendered (tonelOfPackage:), or none. Since slice WS-K45 the texts are compared as the records they declare where they read (ClassDefinitionReader readPackage:, partsOfPackageText:): a disk version that differs from its base in its formatting alone — the comment's lines, a requirement written as a string — is no change, and one that declares the image's record — its requirements, its comment and its policies, its #globals and other keys those of its base — is the image's version, so that a hand-formatted package.st counts as changed in both only where the record changed in the image. A text that does not read is compared as text, as before: it differs, and its adoption says why it is not taken in."
	| record image disk base same changed |
	aBaseTextOrNil = aDiskTextOrNil ifTrue: [ ^ #() ].
	record := PackageManager packageNamed: aPackageName asSymbol.
	image := record isNil ifTrue: [ nil ] ifFalse: [ self tonelOfPackage: record ].
	disk := self class partsOfPackageText: aDiskTextOrNil.
	base := self class partsOfPackageText: aBaseTextOrNil.
	(disk isArray and: [ base isArray and: [ disk = base ] ]) ifTrue: [ ^ #() ].
	same := aDiskTextOrNil isNil
		ifTrue: [ image isNil ]
		ifFalse: [
			disk isArray
				ifTrue: [ record notNil and: [ (self class package: record hasParts: disk named: aPackageName) and: [ (disk at: 6) = (base isArray ifTrue: [ base at: 6 ] ifFalse: [ #() printString ]) ] ] ]
				ifFalse: [ image notNil and: [ image trimmed = aDiskTextOrNil trimmed ] ] ].
	same ifTrue: [ ^ #() ].
	changed := aBaseTextOrNil isNil
		ifTrue: [ image notNil ]
		ifFalse: [
			base isArray
				ifTrue: [ record isNil or: [ (self class package: record hasParts: base named: aPackageName) not ] ]
				ifFalse: [ image isNil or: [ image trimmed ~= aBaseTextOrNil trimmed ] ] ].
	^ { { 'package ', aPackageName. #package. aPackageName. nil. nil. (changed ifTrue: [ #both ] ifFalse: [ #disk ]). aDiskTextOrNil. nil. image. aBaseTextOrNil } asReadOnlyCopy }
]

{ #category : #'disk changes' }
SourcesWriter class >> partsOfPackageText: aTextOrNil [
	"What a package.st's text declares, for a comparison (slice WS-K45; ClassDefinitionReader readPackage:): a read-only { name. requires. comment. temporaries. classVariables. others' text } — the comment nil when empty and with LF for its line ends, the #globals and other keys printed —, nil for no text, #unreadable for one that does not read."
	| read |
	aTextOrNil isNil ifTrue: [ ^ nil ].
	read := [ ClassDefinitionReader readPackage: aTextOrNil ] on: Error do: [ :error | error return: nil ].
	read isNil ifTrue: [ ^ #unreadable ].
	^ { read at: 1. read at: 2. ((read at: 3) isNil or: [ (read at: 3) isEmpty ]) ifTrue: [ nil ] ifFalse: [ (read at: 3) copyReplaceAll: (String with: Character cr with: Character lf) with: Character lf asString ]. read at: 4. read at: 5. (read at: 6) asArray printString } asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter class >> package: aPackage hasParts: someParts named: aPackageName [
	"Whether the package record aPackage is what someParts (partsOfPackageText:) declare for the directory aPackageName: the same name, requirements, comment — none and the empty one alike — and policies. The #globals and other keys are no part of a record."
	^ (someParts at: 1) asString = aPackageName asString
		and: [ (someParts at: 2) asArray = (aPackage requires asArray collect: [ :each | each asSymbol ])
		and: [ (ClassDefinition isComment: (someParts at: 3) like: ((aPackage comment isNil or: [ aPackage comment isEmpty ]) ifTrue: [ nil ] ifFalse: [ aPackage comment ]))
		and: [ (someParts at: 4) == aPackage temporaries
		and: [ (someParts at: 5) == aPackage classVariables ] ] ] ]
]


{ #category : #reading }
SourcesWriter >> sourceOfChunk: aChunk of: bytes [
	"A chunk's method source as the Tonel reader keeps it: the pattern, a space and the body (chunk:of:holds:'s comparison, and what code.loadFromDisk saves)."
	^ (bytes decodeUtf8From: (aChunk at: 6) to: (aChunk at: 7) - 1), ' ', (bytes decodeUtf8From: (aChunk at: 7) + 1 to: (aChunk at: 3) - 1)
]

{ #category : #chunks }
SourcesWriter >> categoryOfChunk: aChunk of: bytes [
	"The category that the dictionary before a chunk names, a Symbol, or nil without one, as the builder reads it: in any place among other keys, with or without quotes. Nil too for a dictionary that doesn't read (isRead:of:)."
	(aChunk at: 8) isNil ifTrue: [ ^ nil ].
	^ [ ClassDefinitionReader categoryIn: (bytes decodeUtf8From: (aChunk at: 1) to: (aChunk at: 8)) ] on: Error do: [ :error | error return: nil ]
]

{ #category : #chunks }
SourcesWriter >> isRead: aChunk of: bytes [
	"Whether the builder reads the dictionary before a chunk, if there is one. It doesn't read {#category:#x}, for instance, where the colon is a part of the key."
	(aChunk at: 8) isNil ifTrue: [ ^ true ].
	^ [ ClassDefinitionReader categoryIn: (bytes decodeUtf8From: (aChunk at: 1) to: (aChunk at: 8)). true ] on: Error do: [ :error | error return: false ]
]

{ #category : #reading }
SourcesWriter class >> commentAndDefinitionOf: aHeaderString [
	"A class file's header cut in two, a read-only { comment or nil. definition }: the leading comment — its doubled quotes made single — and the Class dictionary after it, as code.defineClass takes them."
	| var pos out var comment |
	pos := 1.
	[ pos <= aHeaderString size and: [ (aHeaderString at: pos) isSeparator ] ] whileTrue: [ pos := pos + 1 ].
	(pos <= aHeaderString size and: [ (aHeaderString at: pos) = $" ]) ifFalse: [
		^ { nil. (aHeaderString copyFrom: pos to: aHeaderString size) trimmed } asReadOnlyCopy ].
	out := StringBuilder new.
	pos := pos + 1.
	comment := nil.
	[ comment isNil and: [ pos <= aHeaderString size ] ] whileTrue: [
		(aHeaderString at: pos) = $"
			ifTrue: [
				(pos < aHeaderString size and: [ (aHeaderString at: pos + 1) = $" ])
					ifTrue: [ out nextPut: $". pos := pos + 2 ]
					ifFalse: [ comment := out contents. pos := pos + 1 ] ]
			ifFalse: [ out nextPut: (aHeaderString at: pos). pos := pos + 1 ] ].
	^ { comment ifNil: [ out contents ]. (aHeaderString copyFrom: pos to: aHeaderString size) trimmed } asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> adopted: aPath hash: aHashOrNil keep: someKeys [
	"adopted:hash:keep:taken: with no target taken in otherwise."
	^ self adopted: aPath hash: aHashOrNil keep: someKeys taken: #()
]

{ #category : #requests }
SourcesWriter >> adopted: aPath hash: aHashOrNil keep: someKeys taken: someTakenKeys [
	"After a session applied the disk's versions of aPath's targets (ToolSession's code.loadFromDisk; ADR-035 K.8), the file's bytes aHashOrNil as the session saw them: polled again; when every target changed on disk is the image's now but those someKeys names — whose image's versions the user kept —, the file is taken in (adopt:hash:, so that under the change journal it is what the rewind's detection expects too) and the kept ones are written over it. someTakenKeys names targets the session took in otherwise — the removals of a class file moved to another package directory, which its move kept (ToolSession >> movesIn:). Answers a read-only { state. written. warnings. remaining }: state #adopted, #changedAgain (the file changed after it was read: nothing taken) or #remaining (remaining the keys of the targets still differing: one could not be taken in)."
	({ aPath. aHashOrNil. someKeys. someTakenKeys } allSatisfy: [ :each | self isPlain: each ]) ifFalse: [ ^ { #changedAgain. #(). #('the sources writer takes plain data alone: nothing was taken in'). #() } asReadOnlyCopy ].
	^ (self adoptedFiles: { { aPath. aHashOrNil. someKeys. someTakenKeys } }) first
]

{ #category : #requests }
SourcesWriter >> adoptedFiles: someFiles [
	"adopted:hash:keep:taken: for each of someFiles, { path. hash. keep. taken } each, and its answers in their order. All are polled at once, and all compared: one poll for each of 2,000 files listed every file that still differed each time. Nothing, and no answer, for anything but plain data."
	| answers paths twins |
	(self isPlain: someFiles) ifFalse: [ ^ #() ].
	self look: (someFiles collect: [ :each | each at: 1 ]) asArray.
	self compareAll: (someFiles collect: [ :each | each at: 1 ]).
	answers := (someFiles collect: [ :each | self settle: (each at: 1) hash: (each at: 2) keep: (each at: 3) taken: (each at: 4) ]) asArray.
	paths := (1 to: answers size) collect: [ :index | ((answers at: index) at: 1) = #adopted ifTrue: [ (someFiles at: index) at: 1 ] ifFalse: [ nil ] ].
	twins := self twinsOf: (paths reject: [ :each | each isNil ]).
	^ ((1 to: answers size) collect: [ :index | | answer |
		answer := answers at: index.
		(twins at: (paths at: index) ifAbsent: [ nil ])
			ifNil: [ answer ]
			ifNotNil: [ :sentences | { answer at: 1. answer at: 2. ((answer at: 3), sentences) asReadOnlyCopy. answer at: 4 } asReadOnlyCopy ] ]) asArray asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> settle: aPath hash: aHashOrNil keep: someKeys taken: someTakenKeys [
	"adopted:hash:keep:taken: of one file that was polled just now."
	| entry remaining written warnings |
	entry := diverged at: aPath ifAbsent: [ nil ].
	entry isNil ifTrue: [
		"Every difference taken in, which the poll found: the file taken in all the same."
		(self adopt: aPath hash: aHashOrNil) ifFalse: [ ^ { #changedAgain. #(). #(). #() } asReadOnlyCopy ].
		^ [ :report | { #adopted. report at: 1. report at: 2. #() } asReadOnlyCopy ] value: (self writeOwedIn: aPath) ].
	(entry at: 1) = aHashOrNil ifFalse: [ ^ { #changedAgain. #(). #(). #() } asReadOnlyCopy ].
	"The host handed its text over to nobody, so nobody knows what of it is in the image."
	(self isUncompared: aPath epoch: RuntimeDiagnostics codeModificationEpoch) ifTrue: [ ^ { #changedAgain. #(). { aPath, ' could not be read and compared with the image: it is taken for a file that still differs' }. #() } asReadOnlyCopy ].
	remaining := ((entry at: 2) reject: [ :target | (someKeys includes: (target at: 1)) or: [ someTakenKeys includes: (target at: 1) ] ]) collect: [ :target | target at: 1 ].
	remaining isEmpty ifFalse: [ ^ { #remaining. #(). #(). remaining asArray asReadOnlyCopy } asReadOnlyCopy ].
	(self adopt: aPath hash: aHashOrNil) ifFalse: [ ^ { #changedAgain. #(). #(). #() } asReadOnlyCopy ].
	self forget: aPath.
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	[ :report |
		written addAll: (report at: 1).
		warnings addAll: (report at: 2) ] value: (self writeOwedIn: aPath).
	(entry at: 2) do: [ :target |
		(someKeys includes: (target at: 1)) ifTrue: [ | report |
			report := self syncTarget: target.
			written addAll: (report at: 1).
			warnings addAll: (report at: 2) ] ].
	^ { #adopted. written asArray asReadOnlyCopy. warnings asArray asReadOnlyCopy. #() } asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> writeNewNames: someMethods [
	"Write someMethods, { className. side. selector } each, whose sources got a variable's new name by themselves when its class's header was taken in from the disk. The files have the old name still, and no image could be built from them; and since the disk changed nothing in these methods, they are no targets that anybody would take in or write. So one that can't be written now, its file differing in something else that wasn't taken in, is owed, and written as soon as the file is (adopted:hash:keep:taken:) or is back at its base. Answers a read-only { written. warnings }."
	| written warnings |
	(self isPlain: someMethods) ifFalse: [ ^ self notPlainAnswer ].
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	someMethods do: [ :each | | class |
		class := self boundClassNamed: (each at: 1).
		self add: (self sync: (each at: 1) categories: (class == nil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: class ]) only: { (each at: 2) asSymbol. (each at: 3) asSymbol } header: false) to: written and: warnings ].
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #'disk changes' }
SourcesWriter >> twinsOf: somePaths [
	"The path -> a sentence for each file of the same class that has methods of it too, for those of somePaths, files just taken in, that have such a twin: a copy that somebody made by hand. Neither file is touched, and no build takes the project until one of them gives the method up. Each file is read once however many of somePaths there are."
	| files twins |
	files := (somePaths reject: [ :path | path endsWith: '/package.st' ]) asSet.
	twins := Dictionary new.
	files isEmpty ifTrue: [ ^ twins ].
	(self filesOfAll: (files collect: [ :path | path copyFrom: (path indexOf: $/) + 1 to: (path indexOf: $.) - 1 ]) asSet asArray) keysAndValuesDo: [ :name :paths | | class |
		class := self boundClassNamed: name.
		(class == nil or: [ paths size < 2 ]) ifFalse: [ | places |
			places := Dictionary new.
			paths do: [ :path |
				(self keysOfChunks: (self bytesForABuildAt: path)) do: [ :key | (places at: key ifAbsentPut: [ OrderedCollection new ]) add: path ] ].
			paths do: [ :mine | (files includes: mine) ifTrue: [ | both |
				both := Dictionary new.
				places keysAndValuesDo: [ :key :all | (all size > 1 and: [ all includes: mine ]) ifTrue: [
					all do: [ :other | other = mine ifFalse: [ (both at: other ifAbsentPut: [ OrderedCollection new ]) add: key ] ] ] ].
				both isEmpty ifFalse: [
					twins at: mine put: (both keys asArray sorted collect: [ :other | self sayThat: (both at: other) asArray of: class areIn: mine and: other ]) ] ] ] ] ].
	^ twins
]

{ #category : #'disk changes' }
SourcesWriter >> bytesForABuildAt: aPath [
	"The bytes of the file aPath, one of filesOfAll:, or nil where no build reads it, in a folder without package.st."
	(foreign includesKey: aPath) ifTrue: [ ^ foreign at: aPath ].
	^ (self read: (aPath copyFrom: 1 to: (aPath indexOf: $/)), 'package.st') isNil ifTrue: [ nil ] ifFalse: [ self read: aPath ]
]

{ #category : #'disk changes' }
SourcesWriter >> sayThat: someKeys of: aClass areIn: aPath and: anotherPath [
	^ (self namesOf: someKeys in: aClass), (someKeys size = 1 ifTrue: [ ' is' ] ifFalse: [ ' are' ]), ' in two files now, ', aPath, ' and ', anotherPath, ', and no build takes that. ', (self whichToKeep: someKeys first of: aClass among: { aPath. anotherPath })
]

{ #category : #'disk changes' }
SourcesWriter >> whichToKeep: aKey of: aClass among: twoPaths [
	"What to delete of a method that is in both files: it stays where its category puts it in the image."
	| method right |
	method := self methodNamed: aKey in: aClass.
	method isNil ifTrue: [ ^ 'Delete it in one of them' ].
	right := (renderer isExtensionCategory: method category)
		ifTrue: [ ((PackageManager packageOfCategory: method category) ifNil: [ '' ]) asString, '/', (Behavior nameOf: aClass) asString, '.extension.st' ]
		ifFalse: [ ((Behavior packageOf: aClass) ifNil: [ '' ]) asString, '/', (Behavior nameOf: aClass) asString, '.class.st' ].
	(twoPaths includes: right) ifFalse: [ ^ 'Delete it in one of them' ].
	^ 'Delete it in ', (twoPaths detect: [ :each | each ~= right ]), ': its category', (method category isNil ifTrue: [ '' ] ifFalse: [ ', `', method category asString, '`,' ]), ' puts it in the other'
]

{ #category : #'disk changes' }
SourcesWriter >> writeOwedIn: aPath [
	"Write what is owed to the files of the classes that aPath is one of, or to aPath, a package.st. One that was taken in is the package's record by now; one that only came back to its base may still lack what was defined."
	| written warnings |
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	(aPath endsWith: '/package.st') ifTrue: [ | name |
		name := (aPath copyFrom: 1 to: (aPath indexOf: $/) - 1) asSymbol.
		(owedPackages includes: name) ifTrue: [
			(self holdsPackage: name)
				ifTrue: [ owedPackages remove: name ]
				ifFalse: [ self add: (self writePackage: name) to: written and: warnings ] ] ].
	(owed keys select: [ :each | (self pathsOfTarget: { #class. each }) includes: aPath ]) sorted do: [ :each |
		self add: (self writeOwedOf: each) to: written and: warnings ].
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #syncing }
SourcesWriter >> holdsPackage: aPackageName [
	"Whether the package.st of aPackageName declares what its record does, or there is no such package any more."
	| record bytes parts |
	record := PackageManager packageNamed: aPackageName.
	record isNil ifTrue: [ ^ true ].
	bytes := self read: aPackageName asString, '/package.st'.
	bytes isNil ifTrue: [ ^ false ].
	parts := self class partsOfPackageText: (bytes decodeUtf8From: (self bomSizeOf: bytes) + 1 to: bytes size).
	^ parts isArray and: [ self class package: record hasParts: parts named: aPackageName ]
]

{ #category : #'disk changes' }
SourcesWriter >> refusedFiles [
	"Of the files that differ, as I last compared them, those that no build takes, in order: { path. the build's words }. No image starts from the project while there is one."
	| refused |
	refused := OrderedCollection new.
	(diverged keys asArray sorted: [ :a :b | a <= b ]) do: [ :path |
		((diverged at: path) at: 2) do: [ :target | ((target at: 2) == #file and: [ (target at: 9) notNil ]) ifTrue: [ refused add: { path. target at: 9 } asReadOnlyCopy ] ] ].
	^ refused asArray asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> filesOfClasses: someNames [
	"Of each class among someNames { name. the paths of its files on disk that a build reads, those of its extensions among them }, in order (filesOfAll:)."
	((self isPlain: someNames) and: [ someNames notEmpty ]) ifFalse: [ ^ #() ].
	^ ((self filesOfAll: someNames) associations collect: [ :each |
		{ each key. (each value size < 2 ifTrue: [ each value ] ifFalse: [ each value select: [ :path | (self bytesForABuildAt: path) notNil ] ]) asArray asReadOnlyCopy } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> classFilesOf: someFiles [
	"Of someFiles, { className. path } each, class files that are gone, those whose class is on disk at another path: moved to another package's directory (git mv; the review of slice WS-MV5, m2). Each as { className. path. the keys of the methods that its file has there (methodKeysIn:) }. One poll for all of them: a new file is one that differs, or one that was found like the image (likeImage), or it was taken in already and is the one of the package the class is in."
	| homes found |
	((self isPlain: someFiles) and: [ someFiles notEmpty ]) ifFalse: [ ^ #() ].
	self poll.
	homes := Dictionary new.
	{ diverged keys. likeImage } do: [ :paths | paths do: [ :path | (path endsWith: '.class.st') ifTrue: [
		(homes at: (self classNameIn: path) ifAbsentPut: [ Set new ]) add: path ] ] ].
	found := OrderedCollection new.
	someFiles do: [ :each | | var paths class elsewhere |
		paths := (homes at: (each at: 1) ifAbsent: [ #() ]) asArray sorted.
		class := self boundClassNamed: (each at: 1).
		(class ~~ nil and: [ (Behavior packageOf: class) notNil ]) ifTrue: [ paths := paths copyWith: (Behavior packageOf: class) asString, '/', (each at: 1), '.class.st' ].
		elsewhere := paths detect: [ :path | path ~= (each at: 2) and: [ (self read: path) notNil ] ] ifNone: [ nil ].
		elsewhere isNil ifFalse: [ found add: { each at: 1. each at: 2. self methodKeysIn: elsewhere } asReadOnlyCopy ] ].
	^ found asArray asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> classNameIn: aPath [
	"Shape of Shapes/Shape.class.st."
	| file |
	file := aPath copyFrom: (aPath indexOf: $/) + 1 to: aPath size.
	^ file copyFrom: 1 to: file size - '.class.st' size
]

{ #category : #requests }
SourcesWriter >> methodKeysIn: aPath [
	"The keys of the methods the file aPath holds on disk ('instance area', 'class new'; wordOfKey:), a read-only Array: what a class file moved elsewhere still defines."
	| bytes split |
	(aPath ~~ nil and: [ self isPlain: aPath ]) ifFalse: [ ^ #() ].
	bytes := self read: aPath.
	bytes isNil ifTrue: [ ^ #() ].
	split := self chunksOf: bytes.
	split isNil ifTrue: [ ^ #() ].
	^ ((split at: 2) collect: [ :chunk | self wordOfKey: { chunk at: 4. chunk at: 5 } ]) asArray asReadOnlyCopy
]

{ #category : #'disk changes' }
SourcesWriter >> syncTarget: aTarget [
	"Write the image's version of aTarget over its file (a target the user kept: adopted:hash:keep:): its method's chunk, its class's files, its package's record. Answers { written. warnings }."
	| kind class |
	kind := aTarget at: 2.
	kind == #package ifTrue: [ ^ self syncPackage: (aTarget at: 3) ].
	class := self boundClassNamed: (aTarget at: 3).
	kind == #method ifTrue: [
		^ self syncMethod: (aTarget at: 5) side: (aTarget at: 4) className: (aTarget at: 3) categories: (class == nil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: class ]) ].
	^ self syncClass: (aTarget at: 3) categories: (class == nil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: class ])
]
