"I rewrite the Tonel files of the image's packages after the browser's edits, under manytalk serve --sources-dir <dir> (ADR-021 D.6, D.8; slice WS-E8.4): the command grants one directory — a working copy of corpus/ —, spawns me as an actor over it (spawnOn:, the actor named sources writer; WebTools spawnListenerOn:assetsDir:sourcesDir:) and every connection task hands my reference to its ToolSession, which asks me after every successful code.save and code.removeMethod. My turns are the one writer of the files, so two tabs' changes of one class never write over each other; and each turn renders what the image holds at that moment, so a file always ends with the image's latest state whatever the order of the requests.

What I write. The class's own file, <Package>/<Class>.class.st (its package as the class answers it), and the files of the packages that extend it, <Package>/<Class>.extension.st (a method filed under *Package, the Tonel convention) — only for a package PackageManager knows, loaded or defined (ADR-021 C.6); a class of no package has no file. A file is edited, not regenerated: I read it (fileRead, granted under the same directory), cut it into its header and its methods' chunks as mt_syntax's Tonel reader does (chunksOf:, over the bytes, never character by character: a String's at: is not constant-time once it holds non-ASCII text), and replace, add or remove the chunk of the method that changed, in place, keeping every other byte — the header (the comment, #type, #exportDescriber, the class-side forms, the file's own formatting), the order and the text of the other methods —, so a save shows in a diff as that method's change alone; a method new to the file goes after its last method, one that left it goes with the blank lines before it. The chunk is rendered by code.export's rendering (ToolSession >> tonelOfMethod:of:). A file that does not exist yet is rendered whole (ToolSession >> tonelOfClass:, tonelOfExtensionsOf:inPackage:) — a class or package the image defined —, and an extension file whose last method left keeps its Extension header. Every write replaces the whole file at once (fileWrite: a temporary file renamed over it), so a reader never sees half of one.

The requests (my actor protocol; a ToolSession asks them with request:withArguments: and waits for the reply): syncMethod:side:className:categories: after a method save or removal — the categories are the extension categories the class's methods had before the change (*Package), so that a method that moved out of an extension file leaves it —; syncClass:categories: the whole class's files, the header rendered from the image (definitionOf:, keeping the file's #type and #exportDescriber where the image cannot answer them) and every method chunk made the image's; syncPackage: a package's package.st from PackageManager's record. Each answers a read-only { written. warnings }: the paths written, relative to the directory, and one sentence per file that could not be written or read; a failure never undoes the image's change (the session reports the sentences as the reply's warnings). syncClass: and syncPackage: are the hooks slice WS-E8.2 calls after code.defineClass, a new version and the package operations; a removed class or package cannot be written — fileWrite replaces files and deletes none —, so classRemoved:package: and packageRemoved: answer the sentence naming what to delete by hand.

Under a project (manytalk serve --project; ADR-035 B.4, B.5, the administrator's decision D119; slice WS-AP1) the directory is the project's sources root and I am confined to the application's packages: the host hands me their names (spawnOn:applicationPackages:, applicationPackages), and I write the files of an application package alone — one of those names, or a package defined at run time, which has no other root —, never a file of a package of the kernel's root: a kernel class's own file is left alone when an extension of the application changes it, and a kernel package's package.st is a warning, not a write. ToolSession asks me for the names (applicationPackages) and refuses before effect every change that would alter what the kernel's root defines; I am the second line, so that one image never has two rules. Without a project I write every package PackageManager knows, as before.

Since slice WS-RJ1 (ADR-035 J.3) a unit's snapshot of the sources root is taken in my turn (snapshotUnit:, the host's sourcesSnapshot), so that it never sees half a change; and the host follows each of my writes, so that a comparison of the root before a call (J.7) knows what it should hold.

What I never do: write outside the directory or any file but those three kinds (the host refuses it whatever I ask: mt_net::sources), write inside a transaction (fileWrite is an external effect, refused before effect), or change the image. The files are the user's working copy: a file edited on disk while the image runs keeps those edits outside the chunk I replace, and the image's version of a method wins inside it. For the tests I am built over another file access than SystemFile (on:files:, RecordingFiles) and used as a plain object, my requests sent directly."
Class {
	#name : #SourcesWriter,
	#superclass : #IdentityObject,
	#instVars : [ 'directory', 'files', 'renderer', 'application' ],
	#category : 'Web-Tools'
}

{ #category : #constants }
SourcesWriter class >> actorName [
	"The name of the actor manytalk serve --sources-dir spawns; its turns show under it in the processes tool."
	^ 'sources writer'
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
	renderer := ToolSession on: nil
]

{ #category : #initialization }
SourcesWriter >> setApplicationPackages: someNamesOrNil [
	application := someNamesOrNil isNil
		ifTrue: [ nil ]
		ifFalse: [ (someNamesOrNil collect: [ :each | each asSymbol ]) asArray asReadOnlyCopy ]
]

{ #category : #accessing }
SourcesWriter >> directory [
	"The granted directory, as the host resolved it."
	^ directory
]

{ #category : #requests }
SourcesWriter >> applicationPackages [
	"Under a project (ADR-035 B.4): the application's package names, a read-only Array of Symbols, which ToolSession asks for before every change (ToolSession >> applicationPackages); nil without one."
	^ application
]

{ #category : #requests }
SourcesWriter >> mayWrite: aPackageName [
	"Whether I write the files of aPackageName: always without a project; under one (ADR-035 B.5) when it is an application package — one the host named, or one defined at run time, which is no package the image was built with (Smalltalk packages) — and never a package of the kernel's root."
	| name |
	application isNil ifTrue: [ ^ true ].
	name := aPackageName asSymbol.
	(application includes: name) ifTrue: [ ^ true ].
	^ (Smalltalk packages anySatisfy: [ :each | each name asSymbol == name ]) not
]

{ #category : #requests }
SourcesWriter >> syncMethod: aSelector side: aSide className: aClassName categories: someCategories [
	"After a save or a removal of aClassName's method aSelector on aSide (#instance or #class): make that method's chunk in the class's files what the image holds now — replaced, added or removed —, someCategories being the extension categories (*Package) the class's methods had before the change. Answers a read-only { written. warnings }."
	^ self sync: aClassName categories: someCategories only: { aSide asSymbol. aSelector asSymbol } header: false
]

{ #category : #requests }
SourcesWriter >> syncClass: aClassName categories: someCategories [
	"The hook of slice WS-E8.2 after a class definition, a header change or a new version: make the class's files what the image holds — the header rendered from the image, every method's chunk replaced, added or removed —, someCategories as for syncMethod:side:className:categories:. Answers a read-only { written. warnings }."
	^ self sync: aClassName categories: someCategories only: nil header: true
]

{ #category : #requests }
SourcesWriter >> syncPackage: aPackageName [
	"The hook of slice WS-E8.2 after a package definition: write <Package>/package.st from PackageManager's record of the package. Answers a read-only { written. warnings }."
	| record path |
	record := PackageManager packageNamed: aPackageName asSymbol.
	record isNil ifTrue: [ ^ self answerWritten: #() warnings: { 'no source file for the package ', aPackageName asString, ': PackageManager knows no such package' } ].
	(self mayWrite: aPackageName) ifFalse: [ ^ self answerWritten: #() warnings: { aPackageName asString, '/package.st was not written: ', aPackageName asString, ' is a package of the kernel, whose files a project never writes (ADR-035 B.5)' } ].
	path := aPackageName asString, '/package.st'.
	^ (self write: (self tonelOfPackage: record) to: path)
		ifTrue: [ self answerWritten: { path } warnings: #() ]
		ifFalse: [ self answerWritten: #() warnings: { self notWritten: path } ]
]

{ #category : #requests }
SourcesWriter >> headerExtrasOfClassNamed: aClassName [
	"What the class's file declares and the image cannot answer, for code.export under --sources-dir (ToolSession >> headerExtrasOf:): a read-only { type. exportDescriber } of its header — Symbols or nil (headerExtrasOf:) —, both nil without a readable file."
	| class bytes headerEnd extras |
	class := Smalltalk classNamed: aClassName asSymbol.
	(class isNil or: [ class package isNil ]) ifTrue: [ ^ { nil. nil } asReadOnlyCopy ].
	bytes := self read: class package asString, '/', class name asString, '.class.st'.
	bytes isNil ifTrue: [ ^ { nil. nil } asReadOnlyCopy ].
	headerEnd := self headerEndOf: bytes.
	headerEnd isNil ifTrue: [ ^ { nil. nil } asReadOnlyCopy ].
	extras := self headerExtrasOf: (bytes decodeUtf8From: 1 to: headerEnd).
	^ { extras at: 'type' ifAbsent: [ nil ]. extras at: 'exportDescriber' ifAbsent: [ nil ] } asReadOnlyCopy
]

{ #category : #requests }
SourcesWriter >> snapshotUnit: aUnit [
	"Unit aUnit's snapshot of the sources root (ADR-035 J.3; slice WS-RJ1), taken in my turn, so that it never sees half a change: my turns are the one writer of the files. Answers the snapshot's JSON text — { unit, manifest, files, bytes, stored } — through the host's sourcesSnapshot (SystemJournal snapshot:, or the tests' file access when it answers snapshot:), or a read-only { #failed. why } when the host refused."
	^ [ (files respondsTo: #snapshot:)
			ifTrue: [ files snapshot: aUnit ]
			ifFalse: [ SystemJournal snapshot: aUnit ] ]
		on: Error
		do: [ :error | error return: { #failed. error messageText asString } asReadOnlyCopy ]
]

{ #category : #requests }
SourcesWriter >> classRemoved: aClassName package: aPackageName [
	"The hook of slice WS-E8.2 after a class removal: fileWrite replaces files and deletes none, so the answer's warning names the file to delete by hand."
	^ self answerWritten: #() warnings: { aPackageName asString, '/', aClassName asString, '.class.st was not deleted: remove it by hand (the sources writer replaces files and deletes none)' }
]

{ #category : #requests }
SourcesWriter >> packageRemoved: aPackageName [
	"The hook of slice WS-E8.2 after a package removal: the answer's warning names the directory to delete by hand."
	^ self answerWritten: #() warnings: { aPackageName asString, '/ was not deleted: remove the package directory by hand (the sources writer replaces files and deletes none)' }
]

{ #category : #syncing }
SourcesWriter >> sync: aClassName categories: someCategories only: aKeyOrNil header: aBoolean [
	"Update every file of aClassName — its class file and the extension files of the packages someCategories or its methods name now —, only the chunk aKeyOrNil ({ side. selector }) names or every chunk, the header too when aBoolean. Answers a read-only { written. warnings }."
	| class known written warnings own extensions |
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	class := Smalltalk classNamed: aClassName asSymbol.
	class isNil ifTrue: [ ^ self answerWritten: #() warnings: { 'no source file was written: no class named ', aClassName asString } ].
	known := PackageManager packageNames.
	own := class package.
	(own notNil and: [ known includes: own ])
		ifTrue: [
			"Under a project a kernel class's own file is never written (ADR-035 B.5): the session refused every change of it, so only an extension of the application's brought me here."
			(self mayWrite: own) ifTrue: [
				self update: class kind: #class package: own asString only: aKeyOrNil header: aBoolean written: written warnings: warnings ] ]
		ifFalse: [ warnings add: class name asString, ' belongs to no package PackageManager knows: no source file was written for it' ].
	extensions := Set new.
	(someCategories asArray, (self extensionCategoriesOf: class)) do: [ :category |
		(self packageOfCategory: category among: known) ifNotNil: [ :package |
			(package = own or: [ (self mayWrite: package) not ]) ifFalse: [ extensions add: package asString ] ] ].
	(extensions asArray sorted: [ :a :b | a <= b ]) do: [ :package |
		self update: class kind: #extension package: package only: aKeyOrNil header: false written: written warnings: warnings ].
	^ self answerWritten: written asArray warnings: warnings asArray
]

{ #category : #syncing }
SourcesWriter >> update: aClass kind: aKind package: aPackageName only: aKeyOrNil header: aBoolean written: written warnings: warnings [
	"Make the file of aClass of aKind (#class, its own file; #extension, aPackageName's extension file of it) hold the image's methods that belong to it — only the chunk aKeyOrNil names, or all —, the header too when aBoolean; add its path to written when it was written, a sentence to warnings when it could not be read or written. A file that would not change is not written."
	| path methods bytes var text |
	path := aPackageName, '/', aClass name asString, (aKind == #class ifTrue: [ '.class.st' ] ifFalse: [ '.extension.st' ]).
	methods := self methodsOf: aClass kind: aKind package: aPackageName.
	bytes := self read: path.
	bytes isNil
		ifTrue: [
			"No file: one is rendered whole when the image has something for it."
			(aKind == #extension and: [ methods isEmpty ]) ifTrue: [ ^ self ].
			(aKeyOrNil notNil and: [ (self method: aKeyOrNil in: methods) isNil ]) ifTrue: [ ^ self ].
			text := aKind == #class
				ifTrue: [ renderer tonelOfClass: aClass ]
				ifFalse: [ renderer tonelOfExtensionsOf: aClass inPackage: aPackageName ] ]
		ifFalse: [
			text := self edit: bytes class: aClass methods: methods only: aKeyOrNil header: aBoolean.
			text isNil ifTrue: [ ^ warnings add: path, ' was not written: it does not read as a Tonel class or extension file' ].
			text = (bytes decodeUtf8From: 1 to: bytes size) ifTrue: [ ^ self ] ].
	(self write: text to: path)
		ifTrue: [ written add: path ]
		ifFalse: [ warnings add: (self notWritten: path) ]
]

{ #category : #syncing }
SourcesWriter >> edit: bytes class: aClass methods: someMethods only: aKeyOrNil header: aBoolean [
	"The text of the Tonel file bytes with the chunks aKeyOrNil names (all, when nil) made the image's: a chunk whose method someMethods holds is kept when its source and category are the method's or its text is the method's rendering, and replaced by the rendering otherwise; a chunk whose method someMethods does not hold is removed with the blank lines before it; a method of someMethods no chunk holds is added after the last method. The header is kept, or rendered from the image when aBoolean. nil when bytes do not read as a Tonel class or extension file."
	| split headerEnd out var next seen tail |
	split := self chunksOf: bytes.
	split isNil ifTrue: [ ^ nil ].
	headerEnd := split at: 1.
	out := StringBuilder new.
	aBoolean
		ifTrue: [ out nextPutAll: (self headerOf: aClass replacing: (bytes decodeUtf8From: 1 to: headerEnd)) ]
		ifFalse: [ out nextPutAll: (bytes decodeUtf8From: 1 to: headerEnd) ].
	next := headerEnd + 1.
	seen := Set new.
	(split at: 2) do: [ :chunk |
		| key method |
		key := { chunk at: 4. chunk at: 5 }.
		method := self method: key in: someMethods.
		((aKeyOrNil isNil or: [ key = aKeyOrNil ]) and: [ method isNil ])
			ifTrue: [ "Removed: drop the blank lines before it and the chunk." next := (chunk at: 3) + 1 ]
			ifFalse: [
				out nextPutAll: (bytes decodeUtf8From: next to: (chunk at: 1) - 1).
				method isNil
					ifTrue: [ out nextPutAll: (bytes decodeUtf8From: (chunk at: 1) to: (chunk at: 3)) ]
					ifFalse: [
						seen add: key.
						out nextPutAll: (((aKeyOrNil isNil or: [ key = aKeyOrNil ]) and: [ (self chunk: chunk of: bytes holds: method) not ])
							ifTrue: [ self renderingOf: method ]
							ifFalse: [ bytes decodeUtf8From: (chunk at: 1) to: (chunk at: 3) ]) ].
				next := (chunk at: 3) + 1 ] ].
	tail := bytes decodeUtf8From: next to: bytes size.
	someMethods do: [ :method |
		| key |
		key := self keyOf: method.
		((aKeyOrNil isNil or: [ key = aKeyOrNil ]) and: [ (seen includes: key) not ]) ifTrue: [
			out lf; lf; nextPutAll: (self renderingOf: method) ] ].
	out nextPutAll: tail.
	(tail isEmpty or: [ tail last ~= Character lf ]) ifTrue: [ out lf ].
	^ out contents
]

{ #category : #syncing }
SourcesWriter >> chunk: aChunk of: bytes holds: aMethod [
	"Whether the chunk is aMethod as it stands: its source — the pattern, a space and the body, as the Tonel reader keeps it — and its category the method's, or its text the method's rendering."
	| source metadata |
	source := (bytes decodeUtf8From: (aChunk at: 6) to: (aChunk at: 7) - 1), ' ', (bytes decodeUtf8From: (aChunk at: 7) + 1 to: (aChunk at: 3) - 1).
	metadata := (aChunk at: 8) isNil
		ifTrue: [ nil ]
		ifFalse: [ bytes decodeUtf8From: (aChunk at: 1) to: (aChunk at: 8) ].
	(source = aMethod sourceCode and: [ metadata = (self metadataOf: aMethod) ]) ifTrue: [ ^ true ].
	^ (bytes decodeUtf8From: (aChunk at: 1) to: (aChunk at: 3)) = (self renderingOf: aMethod)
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
	aClass comment ifNotNil: [ :comment |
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
	"The image's methods that belong to the file: for the class file aClass's own methods of both sides, the class side first, the generated initializeDeclaredBindings left out (ToolSession >> ownMethodsOf:); for an extension file the methods of both sides filed under *aPackageName."
	aKind == #class ifTrue: [ ^ (renderer ownMethodsOf: aClass class), (renderer ownMethodsOf: aClass) ].
	^ (renderer extensionMethodsOf: aClass class forPackage: aPackageName), (renderer extensionMethodsOf: aClass forPackage: aPackageName)
]

{ #category : #methods }
SourcesWriter >> keyOf: aMethod [
	"{ side. selector } of a method: #class for a metaclass's, #instance otherwise."
	^ { aMethod methodClass isMeta ifTrue: [ #class ] ifFalse: [ #instance ]. aMethod selector }
]

{ #category : #methods }
SourcesWriter >> method: aKey in: someMethods [
	"The method of someMethods whose { side. selector } is aKey, or nil."
	^ someMethods detect: [ :each | (self keyOf: each) = aKey ] ifNone: [ nil ]
]

{ #category : #methods }
SourcesWriter >> extensionCategoriesOf: aClass [
	"The extension categories (*Package, *Package-protocol) of aClass's methods of both sides."
	^ renderer extensionCategoriesOf: aClass
]

{ #category : #methods }
SourcesWriter >> packageOfCategory: aCategory among: somePackageNames [
	"The package an extension category names — *Package, or *Package-protocol, the longest name of somePackageNames that fits —, or nil."
	| var best |
	best := nil.
	somePackageNames do: [ :each | | name |
		name := each asString.
		((renderer isExtensionCategory: aCategory ofPackage: name)
			and: [ best isNil or: [ name size > best size ] ]) ifTrue: [ best := name ] ].
	^ best
]

{ #category : #files }
SourcesWriter >> read: aRelativePath [
	"The bytes of the file aRelativePath names under the directory, or nil when it does not exist or cannot be read."
	^ [ files read: directory, '/', aRelativePath ] on: Error do: [ :error | error return: nil ]
]

{ #category : #files }
SourcesWriter >> write: aString to: aRelativePath [
	"Replace the file aRelativePath names under the directory with aString's bytes; whether it was written."
	^ [ files write: directory, '/', aRelativePath contents: aString. true ] on: Error do: [ :error | error return: false ]
]

{ #category : #files }
SourcesWriter >> notWritten: aRelativePath [
	"The warning for a file the host refused or could not write."
	^ aRelativePath, ' was not written: the host refused the write or could not complete it (manytalk serve --sources-dir grants the Tonel files of one directory); the image keeps the change'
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
	"The index of the } closing the Class or Extension dictionary of a Tonel file's bytes — after the leading comment and the keyword —, or nil when they do not begin so."
	| var pos |
	pos := self skipSpaceAndComments: bytes from: 1.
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
	"The selector a method pattern declares (ASCII): a unary selector, a binary operator, or the keywords of a keyword pattern joined; nil for a pattern that is none of these."
	| size var pos var start var word keywords |
	size := aPattern size.
	pos := 1.
	[ pos <= size and: [ (aPattern at: pos) isSeparator ] ] whileTrue: [ pos := pos + 1 ].
	pos > size ifTrue: [ ^ nil ].
	(self isNameByte: (aPattern at: pos) codePoint) ifFalse: [
		start := pos.
		[ pos <= size and: [ ((aPattern at: pos) isSeparator or: [ self isNameByte: (aPattern at: pos) codePoint ]) not ] ] whileTrue: [ pos := pos + 1 ].
		^ (aPattern copyFrom: start to: pos - 1) asSymbol ].
	keywords := StringBuilder new.
	[ pos <= size ] whileTrue: [
		start := pos.
		[ pos <= size and: [ self isNameByte: (aPattern at: pos) codePoint ] ] whileTrue: [ pos := pos + 1 ].
		word := aPattern copyFrom: start to: pos - 1.
		(pos <= size and: [ (aPattern at: pos) = $: ]) ifFalse: [
			^ keywords size = 0 ifTrue: [ word asSymbol ] ifFalse: [ keywords contents asSymbol ] ].
		keywords nextPutAll: word; nextPut: $:.
		pos := pos + 1.
		"The argument's name."
		[ pos <= size and: [ (aPattern at: pos) isSeparator ] ] whileTrue: [ pos := pos + 1 ].
		[ pos <= size and: [ self isNameByte: (aPattern at: pos) codePoint ] ] whileTrue: [ pos := pos + 1 ].
		[ pos <= size and: [ (aPattern at: pos) isSeparator ] ] whileTrue: [ pos := pos + 1 ] ].
	^ keywords contents asSymbol
]
