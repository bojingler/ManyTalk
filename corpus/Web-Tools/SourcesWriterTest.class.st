"The sources writer of manytalk serve --sources-dir (ADR-021 D.6; slice WS-E8.4) over RecordingFiles, a plain writer object whose requests the tests send directly: a Tonel file cut as mt_syntax's reader cuts it — the header, each method's chunk with its side and selector, past strings, comments, character literals, quoted symbols and literal arrays holding brackets —; one method's chunk added, replaced in place and removed, every other byte of the file kept; a method moved between the class's file and a package's extension file; a file that does not exist rendered whole; the #type and #exportDescriber only the file declares kept when the header is rendered again; a refused write reported, never raised; a package's manifest; and fileWrite refused inside a transaction before effect. The changes are made on ToolSessionEditFixture under selectors of their own, removed again; the file system is never touched (manytalk test grants no file access: crates/manytalk/tests/serve.rs drives the real one)."
Class {
	#name : #SourcesWriterTest,
	#superclass : #TestCase,
	#instVars : [ 'files', 'writer' ],
	#category : 'Web-Tools'
}

{ #category : #running }
SourcesWriterTest >> setUp [
	files := RecordingFiles new.
	writer := SourcesWriter on: '/sources' files: files
]

{ #category : #support }
SourcesWriterTest >> tonel: aString [
	"aString with every % made a tab: the Tonel files' indentation, written visibly."
	| out |
	out := StringBuilder new.
	aString do: [ :each | each = $% ifTrue: [ out tab ] ifFalse: [ out nextPut: each ] ].
	^ out contents
]

{ #category : #support }
SourcesWriterTest >> classFile [
	"The path of ToolSessionEditFixture's file under the writer's directory."
	^ '/sources/Web-Tools/ToolSessionEditFixture.class.st'
]

{ #category : #support }
SourcesWriterTest >> fixtureFile [
	"ToolSessionEditFixture's file as a user may have written it: the methods not in code.export's order, brackets and quotes in the comment and a method's comment."
	^ self tonel: '"Fixture of the writer''s tests: [brackets] and ""quotes"""
Class {
%#name : #ToolSessionEditFixture,
%#superclass : #IdentityObject,
%#category : ''Web-Tools''
}

{ #category : #fixture }
ToolSessionEditFixture >> original [
%^ #original
]

{ #category : #fixture }
ToolSessionEditFixture class >> classOriginal [
%"a ] in a comment"
%^ #classOriginal
]
'
]

{ #category : #support }
SourcesWriterTest >> install: aSource in: aBehavior classified: aCategory [
	"Install the method aSource spells in aBehavior, as a save through the manager would."
	| method |
	method := Compiler compile: aSource in: aBehavior classified: aCategory.
	aBehavior addSelector: method selector withMethod: method
]

{ #category : #support }
SourcesWriterTest >> removeSelector: aSymbol [
	"A test's clean-up: remove aSymbol from ToolSessionEditFixture when it is there."
	(ToolSessionEditFixture includesSelector: aSymbol) ifTrue: [ ToolSessionEditFixture removeSelector: aSymbol ]
]

{ #category : #support }
SourcesWriterTest >> rendering: aSelector [
	"ToolSessionEditFixture's method aSelector as code.export renders it, with its final line break."
	^ (ToolSession on: nil) tonelOfMethod: (ToolSessionEditFixture compiledMethodAt: aSelector) of: ToolSessionEditFixture
]

{ #category : #tests }
SourcesWriterTest >> testCutsAFileAsTheTonelReaderDoes [
	"chunksOf: (mt_syntax::tonel's method_body_end): the header ends at the } closing the Class dictionary, whatever its strings and the comment before it hold; each method's chunk runs from its metadata (or its class name, without metadata) to the ] closing its body, past brackets in strings, comments, character literals, quoted symbols and literal arrays, with its side and selector — keyword, binary and unary —; a text that is no Tonel file, or a body without its ], answers nil."
	| text bytes split chunks |
	text := self tonel: '"A comment with ""quotes"", [brackets] and { braces }"
Class {
%#name : #Probe,
%#superclass : #IdentityObject,
%#classVars : [ ''local Cache := [ Dictionary new ]'' ],
%#category : ''Probe-{x}''
}

{ #category : #accessing }
Probe >> at: index put: value [
%"a ] in a comment"
%^ { $]. '']''. #'']''. #( foo ] [ bar ). #[ 1 2 ]. [ :x | x ] }
]

"between two methods [ ]"
Probe class >> + other [
%^ self
]

{ #category : #''as yet unclassified'' }
Probe >> unary [ ^ 1 ]
'.
	bytes := text utf8Encoded.
	split := writer chunksOf: bytes.
	self assert: split notNil.
	self assert: 125 equals: (bytes at: (split at: 1)).
	self assert: ((text copyFrom: 1 to: (split at: 1)) endsWith: '''Probe-{x}''
}').
	chunks := split at: 2.
	self assert: #(#instance #class #instance) asArray equals: (chunks collect: [ :each | each at: 4 ]).
	self assert: #(#at:put: #+ #unary) asArray equals: (chunks collect: [ :each | each at: 5 ]).
	self assert: #(93 93 93) asArray equals: (chunks collect: [ :each | bytes at: (each at: 3) ]).
	self assert: 123 equals: (bytes at: ((chunks at: 1) at: 1)).
	self assert: 125 equals: (bytes at: ((chunks at: 1) at: 8)).
	self assert: nil equals: ((chunks at: 2) at: 8).
	self assert: ((chunks at: 2) at: 1) equals: ((chunks at: 2) at: 2).
	self assert: (bytes decodeUtf8From: ((chunks at: 3) at: 2) to: ((chunks at: 3) at: 3)) equals: 'Probe >> unary [ ^ 1 ]'.
	self assert: (writer chunksOf: 'not a Tonel file' utf8Encoded) isNil.
	self assert: (writer chunksOf: 'Class { #name : #X }
X >> broken [ ^ 1' utf8Encoded) isNil
]

{ #category : #tests }
SourcesWriterTest >> testAddsReplacesAndRemovesOneMethodsChunk [
	"syncMethod:side:className:categories: after a save and a removal: the saved method's chunk added after the last method, then replaced in place by its next version, then removed with the blank lines before it — the file back to its bytes —, every other byte kept (the header, the comment, the other methods in their order); each answer names the file written, and a sync that changes nothing writes nothing."
	| original var answer |
	original := self fixtureFile.
	files at: self classFile put: original.
	[ self install: 'toolWriterProbe
	^ ''[probe]''' in: ToolSessionEditFixture classified: #checks.
	answer := writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (answer at: 1).
	self assert: #() asArray equals: (answer at: 2).
	self assert: answer isReadOnly.
	self assert: (files textAt: self classFile) equals: original, (String with: Character lf), (self rendering: #toolWriterProbe).
	self install: 'toolWriterProbe
	^ #changed' in: ToolSessionEditFixture classified: #checks.
	writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: (files textAt: self classFile) equals: original, (String with: Character lf), (self rendering: #toolWriterProbe).
	self assert: ((files textAt: self classFile) includesSubstring: '^ #changed').
	answer := writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #() asArray equals: (answer at: 1).
	self assert: 2 equals: files writes size.
	self removeSelector: #toolWriterProbe.
	writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: (files textAt: self classFile) equals: original ]
		ensure: [ self removeSelector: #toolWriterProbe ]
]

{ #category : #tests }
SourcesWriterTest >> testASourceBeginningWithACommentIsWrittenAsAFileThatReadsBack [
	"Slice WS-MC5 (0.7.0's walkthrough, D160): a method whose source begins with a comment — the browser's save of a comment above the pattern, one holding a [ and a line break here — and one with a comment between its keyword parts are rendered with the pattern alone on the definition line and the comments heading the body, in order; the file cuts as the reader cuts it, each chunk under its selector, its source (the pattern, a space, the body) parsing as the method with its comments; saved again, the method's chunk is the method's already, so nothing is written. Until 0.7.0 the pattern was the first two words, the comment's, and the next build could not read the file."
	| original |
	original := self fixtureFile.
	files at: self classFile put: original.
	[ | var answer text bytes split chunks |
	self install: '"Edited in [
	the browser."
toolWriterCommented: aName
	^ aName' in: ToolSessionEditFixture classified: #checks.
	self install: 'toolWriterAt: i "the index" put: v ^ v' in: ToolSessionEditFixture classified: #checks.
	writer syncMethod: #toolWriterCommented: side: #instance className: 'ToolSessionEditFixture' categories: #().
	answer := writer syncMethod: #toolWriterAt:put: side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #() asArray equals: (answer at: 2).
	text := files textAt: self classFile.
	self assert: (text includesSubstring: (self tonel: 'ToolSessionEditFixture >> toolWriterCommented: aName [
%"Edited in [
%the browser."
%^ aName
]')).
	self assert: (text includesSubstring: (self tonel: 'ToolSessionEditFixture >> toolWriterAt: i put: v [
%"the index"
%^ v
]')).
	bytes := text utf8Encoded.
	split := writer chunksOf: bytes.
	chunks := (split at: 2) select: [ :each | #(#toolWriterCommented: #toolWriterAt:put:) includes: (each at: 5) ].
	self assert: 2 equals: chunks size.
	chunks do: [ :each | | node |
		node := Parser parseMethod: (writer sourceOfChunk: each of: bytes).
		self assert: (each at: 5) equals: node selector.
		self assert: 1 equals: node comments size ].
	answer := writer syncMethod: #toolWriterCommented: side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #() asArray equals: (answer at: 1).
	self assert: 2 equals: files writes size ]
		ensure: [
			self removeSelector: #toolWriterCommented:.
			self removeSelector: #toolWriterAt:put: ]
]

{ #category : #tests }
SourcesWriterTest >> testACommentInAHandWrittenPatternIsNoSelector [
	"Slice WS-MC5: mt_syntax's reader takes everything between >> and the first [ as the pattern, so a hand-written definition line may hold a comment before the pattern or between its parts; the cut names the selectors the reader parses, never the comment (until 0.7.0 a save into such a file added the method a second time, which the next build refused)."
	| bytes split |
	bytes := (self tonel: 'Class { #name : #X }

X >> "a comment" unary [ ^ 1 ]

X >> at: i "the index" put: v [ ^ v ]

X >> "an operator" + other [ ^ other ]
') utf8Encoded.
	split := writer chunksOf: bytes.
	self assert: #(#unary #at:put: #+) asArray equals: ((split at: 2) collect: [ :each | each at: 5 ]).
	self assert: nil equals: (writer selectorOfPattern: '"unterminated ').
	self assert: #at:put: equals: (writer selectorOfPattern: 'at:i put:v')
]

{ #category : #tests }
SourcesWriterTest >> testATextThatWouldNotReadBackIsNotWritten [
	"Slice WS-MC5's guard: before a file is written its new text is cut as the reader cuts it, and the changed method's chunk parsed: 0.7.0's rendering of a source that began with a comment — 'Farewell >> ""Edited in [' — does not read back, so the writer would refuse it, the image keeping the change, where the rendering of today reads back; a text holding a method twice does not read back either."
	[ | method good broken |
	self install: '"Edited in [
	the browser."
toolWriterCommented: aName
	^ aName' in: ToolSessionEditFixture classified: #checks.
	method := ToolSessionEditFixture compiledMethodAt: #toolWriterCommented:.
	good := self fixtureFile, (String with: Character lf), (self rendering: #toolWriterCommented:).
	broken := self fixtureFile, (self tonel: '
{ #category : #checks }
ToolSessionEditFixture >> "Edited in [
%the browser."
toolWriterCommented: aName
%^ aName
]
').
	self assert: (writer text: good readsBackAs: { method } onlyKeys: { { #instance. #toolWriterCommented: } }).
	self assert: (writer text: good readsBackAs: { method } onlyKeys: nil).
	self deny: (writer text: broken readsBackAs: { method } onlyKeys: { { #instance. #toolWriterCommented: } }).
	self deny: (writer text: broken readsBackAs: { method } onlyKeys: nil).
	"A method twice in a file, which the reader refuses (the review of slice WS-MC5, N6)."
	self deny: (writer text: good, (String with: Character lf), (self rendering: #toolWriterCommented:) readsBackAs: { method } onlyKeys: nil) ]
		ensure: [ self removeSelector: #toolWriterCommented: ]
]

{ #category : #tests }
SourcesWriterTest >> testAFileWithAByteOrderMarkIsEditedAndKeepsIt [
	"Slice WS-MC4, its review's m1: a class file an editor saved with UTF-8's byte-order mark reads as without it (the build reads past it), so a method's sync edits it in place, as any file, and a header's sync too; the mark stays the file's first character, every other byte kept."
	| mark original |
	mark := String with: (Character value: 16rFEFF).
	original := mark, self fixtureFile.
	files at: self classFile put: original.
	[ self install: 'toolWriterProbe
	^ ''[probe]''' in: ToolSessionEditFixture classified: #checks.
	writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: (files textAt: self classFile) equals: original, (String with: Character lf), (self rendering: #toolWriterProbe).
	writer syncClass: 'ToolSessionEditFixture' categories: #().
	self assert: ((files textAt: self classFile) beginsWith: mark).
	self assert: ((files textAt: self classFile) includesSubstring: 'toolWriterProbe').
	self deny: ((files textAt: self classFile) allButFirst includesSubstring: mark) ]
		ensure: [ self removeSelector: #toolWriterProbe ]
]

{ #category : #tests }
SourcesWriterTest >> testMovesAMethodBetweenTheClassFileAndAnExtensionFile [
	"A method filed under *Web-Server is an extension of that package: its sync writes Web-Server/ToolSessionEditFixture.extension.st, rendered whole when it does not exist; saved again under a protocol of its own, the method leaves the extension file — whose Extension header stays — and joins the class's file, the categories the class's methods had before the change telling the writer which extension file it left."
	| extensionFile var before var answer |
	extensionFile := '/sources/Web-Server/ToolSessionEditFixture.extension.st'.
	files at: self classFile put: self fixtureFile.
	[ self install: 'toolWriterMoved
	^ #moved' in: ToolSessionEditFixture classified: #'*Web-Server'.
	answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #('Web-Server/ToolSessionEditFixture.extension.st') asArray equals: (answer at: 1).
	self assert: (files textAt: self classFile) equals: self fixtureFile.
	self assert: (files textAt: extensionFile) equals: ((ToolSession on: nil) tonelOfExtensionsOf: ToolSessionEditFixture inPackage: 'Web-Server').
	before := (ToolSession on: nil) extensionCategoriesOf: ToolSessionEditFixture.
	self assert: (before includes: '*Web-Server').
	self install: 'toolWriterMoved
	^ #moved' in: ToolSessionEditFixture classified: #checks.
	answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: before.
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st' 'Web-Server/ToolSessionEditFixture.extension.st') asArray equals: (answer at: 1).
	self assert: (files textAt: self classFile) equals: self fixtureFile, (String with: Character lf), (self rendering: #toolWriterMoved).
	self assert: (files textAt: extensionFile) equals: 'Extension { #name : #ToolSessionEditFixture }
' ]
		ensure: [ self removeSelector: #toolWriterMoved ]
]

{ #category : #tests }
SourcesWriterTest >> testRendersAMissingFileWholeAndKeepsWhatOnlyTheFileDeclares [
	"A class whose file does not exist yet gets it rendered whole, as code.export renders it (ToolSession >> tonelOfClass:); a removal leaves a missing file missing. syncClass:categories: — the hook of slice WS-E8.2 — renders the header from the image but keeps the #type and #exportDescriber only the file declares (#variable, which no reflection tells from #normal; the describer the image does not keep), which headerExtrasOfClassNamed: answers for code.export."
	| var answer header text |
	answer := writer syncMethod: #original side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (answer at: 1).
	self assert: (files textAt: self classFile) equals: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	answer := writer syncMethod: #neverDefinedHere side: #instance className: 'ToolSessionValueFixture' categories: #().
	self assert: #() asArray equals: (answer at: 1).
	self assert: (files textAt: '/sources/Web-Tools/ToolSessionValueFixture.class.st') isNil.
	header := self tonel: '"Fixture of the writer''s tests: [brackets] and ""quotes"""
Class {
%#name : #ToolSessionEditFixture,
%#superclass : #IdentityObject,
%#type : #variable,
%#exportDescriber : #describeForExport,
%#category : ''Web-Tools''
}
'.
	files at: self classFile put: header, (self fixtureFile copyFrom: (self fixtureFile indexOfSubstring: '{ #category : #fixture }') - 1 to: self fixtureFile size).
	self assert: #(#variable #describeForExport) asArray equals: (writer headerExtrasOfClassNamed: 'ToolSessionEditFixture') asArray.
	writer syncClass: 'ToolSessionEditFixture' categories: #().
	text := files textAt: self classFile.
	self assert: (text includesSubstring: '#type : #variable').
	self assert: (text includesSubstring: '#exportDescriber : #describeForExport').
	self assert: (ClassDefinitionReader read: (text utf8Encoded decodeUtf8From: 1 to: (writer headerEndOf: text utf8Encoded))) type == #variable.
	"The image's version of every method wins: the class-side method the file had with a comment of its own is the image's again, the unchanged one kept as it was."
	self deny: (text includesSubstring: 'a ] in a comment').
	self assert: (text includesSubstring: ((ToolSession on: nil) tonelOfMethod: (ToolSessionEditFixture class compiledMethodAt: #classOriginal) of: ToolSessionEditFixture class)).
	self assert: (text includesSubstring: (self tonel: '{ #category : #fixture }
ToolSessionEditFixture >> original [
%^ #original
]'))
]

{ #category : #tests }
SourcesWriterTest >> testReportsARefusedWriteAndWritesPackageManifests [
	"A write the host refuses is a sentence of the answer's warnings naming the file, never an error, and the files stay as they were; syncPackage: — the hook of slice WS-E8.2 after a package definition — writes <Package>/package.st from PackageManager's record in the manifest's form, and a removed class or package is a warning naming what to delete by hand."
	| var answer manifest |
	files at: self classFile put: self fixtureFile.
	files refuse: self classFile.
	[ self install: 'toolWriterRefused
	^ #refused' in: ToolSessionEditFixture classified: #checks.
	answer := writer syncMethod: #toolWriterRefused side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #() asArray equals: (answer at: 1).
	self assert: 1 equals: (answer at: 2) size.
	self assert: (((answer at: 2) at: 1) beginsWith: 'Web-Tools/ToolSessionEditFixture.class.st was not written').
	self assert: (files textAt: self classFile) equals: self fixtureFile ]
		ensure: [ self removeSelector: #toolWriterRefused ].
	manifest := writer tonelOfPackage: (Package name: #'Probe-Package' requires: #(#'Kernel-Objects' #System) temporaries: #immutable classVariables: #classic comment: 'A "probe".').
	self assert: (self tonel: '"A ""probe""."
Package {
%#name : #''Probe-Package'',
%#requires : [ #''Kernel-Objects'', #System ],
%#classVariables : #classic
}
') equals: manifest.
	answer := writer syncPackage: 'Web-Tools'.
	self assert: #('Web-Tools/package.st') asArray equals: (answer at: 1).
	self assert: ((files textAt: '/sources/Web-Tools/package.st') includesSubstring: '#name : #''Web-Tools''').
	self assert: (((writer syncPackage: 'No-Such-Package') at: 2) first includesSubstring: 'No-Such-Package').
	self assert: (((writer classRemoved: 'Gone' package: 'Web-Tools') at: 2) first beginsWith: 'Web-Tools/Gone.class.st was not deleted').
	self assert: (((writer packageRemoved: 'Web-Tools') at: 2) first beginsWith: 'Web-Tools/ was not deleted')
]

{ #category : #tests }
SourcesWriterTest >> testFileWritesAreRefusedInsideATransactionAndWithoutAGrant [
	"fileWrite is an external effect (section 30.1): inside a transaction it is refused at the send, before effect (TransactionEffectError, section 16.6); outside one, manytalk test grants no file access, so the host refuses it and SystemFile signals an Error — what the writer turns into a warning."
	self should: [ Transaction atomic: [ SystemFile write: '/sources/Web-Tools/X.class.st' contents: 'x' ] ] raise: TransactionEffectError.
	self should: [ SystemFile write: '/sources/Web-Tools/X.class.st' contents: 'x' ] raise: Error.
	self assert: 1 equals: ((SourcesWriter on: '/nowhere') syncPackage: 'Web-Tools') last size
]

{ #category : #support }
SourcesWriterTest >> probeFile [
	"ToolSessionEditFixture's file rendered from the image with the probe method toolWriterDisk installed: what the image holds, taken as the file's base."
	^ (ToolSession on: nil) tonelOfClass: ToolSessionEditFixture
]

{ #category : #support }
SourcesWriterTest >> withProbe: aBlock [
	"Evaluate aBlock with the probe method toolWriterDisk installed in ToolSessionEditFixture, its file the image's rendering and the bases taken (RecordingFiles takeBases), removing the probe after."
	[ self install: 'toolWriterDisk
	^ #image' in: ToolSessionEditFixture classified: #checks.
	files at: self classFile put: self probeFile.
	files takeBases.
	aBlock value ] ensure: [ self removeSelector: #toolWriterDisk ]
]

{ #category : #support }
SourcesWriterTest >> editOnDisk: anOldString to: aNewString [
	"A hand edit of the class file: anOldString replaced by aNewString."
	| text at |
	text := files textAt: self classFile.
	at := text indexOfSubstring: anOldString.
	self assert: at > 0.
	files at: self classFile put: (text copyFrom: 1 to: at - 1), aNewString, (text copyFrom: at + anOldString size to: text size)
]

{ #category : #tests }
SourcesWriterTest >> testAFileChangedOnDiskIsNoticedTargetByTargetAndAnnounced [
	"ADR-035 K.8 (slice WS-MV5): a poll finds the file that differs from its base, cuts it and compares it with the image: the method edited on disk is a target of state disk with the disk's source, the untouched methods none; it is announced once, as a record of the writer disk — #methodOnDisk, the disk's source, the image's as the previous one —, and a second poll of the same version announces nothing. A file whose difference is none of the image's targets — the same chunks, other blank lines — is taken as its base again."
	self withProbe: [ | seq polled target records again |
		self assert: #() asArray equals: writer poll.
		self editOnDisk: '^ #image' to: '^ #disk'.
		seq := SystemChangeNotifier latestSeq.
		polled := writer poll.
		self assert: 1 equals: polled size.
		self assert: 'Web-Tools/ToolSessionEditFixture.class.st' equals: ((polled at: 1) at: 1).
		self assert: 1 equals: ((polled at: 1) at: 3) size.
		target := ((polled at: 1) at: 3) at: 1.
		self assert: 'ToolSessionEditFixture >> toolWriterDisk' equals: (target at: 1).
		self assert: #method equals: (target at: 2).
		self assert: #disk equals: (target at: 6).
		self assert: ((target at: 7) includesSubstring: '^ #disk').
		self assert: #checks equals: (target at: 8).
		self assert: ((target at: 9) includesSubstring: '^ #image').
		SystemChangeNotifier flush.
		records := ((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each isOnDisk ].
		self assert: 1 equals: records size.
		self assert: #methodOnDisk equals: records first kind.
		self assert: 'disk' equals: records first writer.
		self assert: #toolWriterDisk equals: records first selector.
		self assert: (records first sourceText includesSubstring: '^ #disk').
		self assert: (records first previousSourceText includesSubstring: '^ #image').
		self deny: records first isMethodChange.
		writer poll.
		SystemChangeNotifier flush.
		again := ((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each isOnDisk ].
		self assert: 1 equals: again size.
		"Back to the image's version: nothing differs, nothing listed."
		self editOnDisk: '^ #disk' to: '^ #image'.
		self assert: #() asArray equals: writer poll.
		"Blank lines alone: the same chunks, taken as the base."
		files at: self classFile put: (files textAt: self classFile), (String with: Character lf), (String with: Character lf).
		self assert: #() asArray equals: writer poll.
		self assert: #() asArray equals: writer poll ]
]

{ #category : #tests }
SourcesWriterTest >> testAWriteOverAFileChangedOnDiskIsRefusedAndSaysHow [
	"ADR-035 K.7 (slice WS-MV5): once a file changed on disk, a session's check before a change of its class answers the conflict naming the file and its targets, and the writer's own write of it — the host's compare refusing — is never made: the warning says the file changed on disk and to take it in first; the file keeps the hand edit."
	self withProbe: [ | refusal answer |
		self assert: (writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }) isNil.
		self editOnDisk: '^ #image' to: '^ #disk'.
		refusal := writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }.
		self assert: #conflict equals: (refusal at: 1).
		self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (refusal at: 2) asArray.
		self assert: ((refusal at: 3) includesSubstring: 'ToolSessionEditFixture >> toolWriterDisk').
		self assert: ((refusal at: 3) includesSubstring: 'adopt_changes').
		self assert: (writer refusalForTargets: { { #class. 'SourcesWriterTest' } }) isNil.
		self install: 'toolWriterDisk
	^ #saved' in: ToolSessionEditFixture classified: #checks.
		answer := writer syncMethod: #toolWriterDisk side: #instance className: 'ToolSessionEditFixture' categories: #().
		self assert: #() asArray equals: (answer at: 1).
		self assert: (((answer at: 2) at: 1) includesSubstring: 'changed on disk since the image read or wrote it').
		self assert: ((files textAt: self classFile) includesSubstring: '^ #disk') ]
]

{ #category : #tests }
SourcesWriterTest >> testATargetChangedInBothIsSoMarked [
	"ADR-035 K.8: a method the image changed since the base — its write refused, say — and the disk changed too is of state both, so that taking the files in chooses it one by one."
	self withProbe: [ | target |
		self editOnDisk: '^ #image' to: '^ #disk'.
		self install: 'toolWriterDisk
	^ #mine' in: ToolSessionEditFixture classified: #checks.
		target := (((writer poll) at: 1) at: 3) at: 1.
		self assert: #both equals: (target at: 6).
		self assert: ((target at: 9) includesSubstring: '^ #mine').
		self assert: ((target at: 10) includesSubstring: '^ #image') ]
]

{ #category : #tests }
SourcesWriterTest >> testAFileTakenInIsItsBaseAgainAndAKeptTargetIsWritten [
	"ADR-035 K.8: adopted:hash:keep: after the image took the disk's version in makes the file its base again — nothing listed, the next write goes through —; a file that changed again since it was read is left listed (changedAgain); a target the user kept as the image's is written over the file once the rest is taken in."
	self withProbe: [ | var entry var answer |
		self editOnDisk: '^ #image' to: '^ #disk'.
		entry := writer poll at: 1.
		self assert: #changedAgain equals: ((writer adopted: (entry at: 1) hash: 'h-other' keep: #()) at: 1).
		self assert: #remaining equals: ((writer adopted: (entry at: 1) hash: (entry at: 2) keep: #()) at: 1).
		answer := writer adopted: (entry at: 1) hash: (entry at: 2) keep: #('ToolSessionEditFixture >> toolWriterDisk').
		self assert: #adopted equals: (answer at: 1).
		self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (answer at: 2).
		self assert: ((files textAt: self classFile) includesSubstring: '^ #image').
		self assert: #() asArray equals: writer poll.
		self editOnDisk: '^ #image' to: '^ #disk'.
		entry := writer poll at: 1.
		self install: 'toolWriterDisk
	^ #disk' in: ToolSessionEditFixture classified: #checks.
		answer := writer adopted: (entry at: 1) hash: (entry at: 2) keep: #().
		self assert: #adopted equals: (answer at: 1).
		"Taken in as an adoption, which the change journal follows (the review's M1), though the poll before it found nothing left to take."
		self assert: (files adoptions includes: (entry at: 1)).
		self assert: #() asArray equals: writer poll.
		self install: 'toolWriterDisk
	^ #again' in: ToolSessionEditFixture classified: #checks.
		answer := writer syncMethod: #toolWriterDisk side: #instance className: 'ToolSessionEditFixture' categories: #().
		self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (answer at: 1) ]
]

{ #category : #tests }
SourcesWriterTest >> testAPackageStIsComparedAsTheRecordItDeclares [
	"Slice WS-K45 (ADR-035 K.8): a package.st is compared as the record it declares (ClassDefinitionReader readPackage:) — the requirements written as strings, the comment as #comment, the same record: no change, the file its base again —; a comment edited on disk is the target package <name> of state disk, announced once as #packageOnDisk with the disk's text and the image's rendering; the record changed in the image too makes it both; a text that does not read differs, as text."
	| name path var record var seq var polled var target |
	name := ('K45Probe', (Array new: 1) identityHash printString, 'x') asSymbol.
	path := '/sources/', name, '/package.st'.
	[ PackageManager apply: (PackageDefinition name: name requires: #(#'Kernel-Objects') comment: 'The probe of SourcesWriterTest.') ifRefused: [ :refusal | self fail: refusal text ].
	record := PackageManager packageNamed: name.
	files at: path put: (writer tonelOfPackage: record).
	files takeBases.
	self assert: #() asArray equals: writer poll.
	files at: path put: 'Package { #name : ''', name, ''', #requires : [ ''Kernel-Objects'' ], #comment : ''The probe of SourcesWriterTest.'', #temporaries : #immutable }'.
	self assert: #() asArray equals: writer poll.
	self assert: #() asArray equals: writer poll.
	files at: path put: '"Edited on disk."
Package { #name : #', name, ', #requires : [ #''Kernel-Objects'' ] }'.
	seq := SystemChangeNotifier latestSeq.
	polled := writer poll.
	self assert: 1 equals: polled size.
	target := ((polled at: 1) at: 3) at: 1.
	self assert: { 'package ', name. #package. name asString. #disk } equals: { target at: 1. target at: 2. target at: 3. target at: 6 }.
	self assert: ((target at: 7) includesSubstring: 'Edited on disk.').
	self assert: ((target at: 9) includesSubstring: 'The probe of SourcesWriterTest.').
	SystemChangeNotifier flush.
	self assert: 1 equals: (((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each kind == #packageOnDisk ]) size.
	PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Changed in the image.') ifRefused: [ :refusal | self fail: refusal text ].
	target := ((writer poll at: 1) at: 3) at: 1.
	self assert: #both equals: (target at: 6).
	self assert: ((target at: 9) includesSubstring: 'Changed in the image.').
	files at: path put: 'Package { #name : '.
	target := ((writer poll at: 1) at: 3) at: 1.
	self assert: #package equals: (target at: 2).
	self assert: 'Package { #name : ' equals: (target at: 7) ]
		ensure: [ PackageManager apply: (PackageRemoval name: name) ifRefused: [ :each | each ] ]
]

{ #category : #tests }
SourcesWriterTest >> testADifferingPackageStStarvesNoLaterFile [
	"The review of slice WS-K45 (2): a package.st that differs is compared again only once its package's record changed (comparisonKeyOf:epoch:, the record's state), not at every poll, so that under the host's bound of a few texts a poll (here one) a file after it is compared at the next poll, and the package.st again once the record changed in the image."
	| name path b var first var second var third |
	name := ('K45Starve', (Array new: 1) identityHash printString, 'x') asSymbol.
	path := '/sources/', name, '/package.st'.
	b := '/sources/Web-Tools/SourcesWriterProbeB.class.st'.
	[ PackageManager apply: (PackageDefinition name: name requires: #(#'Kernel-Objects') comment: 'The starving probe.') ifRefused: [ :refusal | self fail: refusal text ].
	files at: path put: (writer tonelOfPackage: (PackageManager packageNamed: name)).
	files at: b put: (self probeClassFile: 'SourcesWriterProbeB' methods: 2 changing: nil).
	files takeBases.
	files textFiles: 1.
	files at: path put: '"Edited on disk."
Package { #name : #', name, ', #requires : [ #''Kernel-Objects'' ] }'.
	files at: b put: (self probeClassFile: 'SourcesWriterProbeB' methods: 2 changing: 2).
	first := writer poll.
	self assert: { name, '/package.st'. 'Web-Tools/SourcesWriterProbeB.class.st' } equals: (first collect: [ :entry | entry at: 1 ]) asArray.
	self assert: #(1 0) asArray equals: (first collect: [ :entry | (entry at: 3) size ]) asArray.
	second := writer poll.
	self assert: #(1 1) asArray equals: (second collect: [ :entry | (entry at: 3) size ]) asArray.
	PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Changed in the image.') ifRefused: [ :refusal | self fail: refusal text ].
	third := writer poll.
	self assert: #both equals: ((((third at: 1) at: 3) at: 1) at: 6) ]
		ensure: [ PackageManager apply: (PackageRemoval name: name) ifRefused: [ :each | each ] ]
]

{ #category : #tests }
SourcesWriterTest >> testAFileBackAtItsBaseIsAnnouncedAsGone [
	"The review of slice WS-K45 (6; since WS-MV5 the return published nothing): a file changed on disk and announced, then put back as its base had it, is no longer listed and its target is published once more as a change on disk whose disk version is the base's — the image's here —, so that a page's bar and a workspace told of the change hear that it went; a poll after it publishes nothing."
	self withProbe: [ | seq var records |
		self editOnDisk: '^ #image' to: '^ #disk'.
		self assert: 1 equals: writer poll size.
		seq := SystemChangeNotifier latestSeq.
		self editOnDisk: '^ #disk' to: '^ #image'.
		self assert: #() asArray equals: writer poll.
		SystemChangeNotifier flush.
		records := ((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each isOnDisk ].
		self assert: 1 equals: records size.
		self assert: #methodOnDisk equals: records first kind.
		self assert: #toolWriterDisk equals: records first selector.
		self assert: (records first sourceText includesSubstring: '^ #image').
		"Since slice WS-K45b marked returned, the announcement before it not."
		self assert: records first isReturned.
		self assert: #() asArray equals: writer poll.
		SystemChangeNotifier flush.
		self assert: 1 equals: (((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each isOnDisk ]) size ]
]

{ #category : #tests }
SourcesWriterTest >> testAnUnreadFileBackAtItsBaseIsAnnouncedReturned [
	"Slice WS-K45b (3): a class file that no longer reads as Tonel — its keyword followed by no dictionary — is one target, the whole file (unreadTargetOf:hash:), announced as a change on disk with no version; put back as its base had it, it is announced once more, marked returned and with no version either — the poll's records of a file it could not read are told that it went as any other's."
	self withProbe: [ | seq var records |
		seq := SystemChangeNotifier latestSeq.
		self editOnDisk: 'Class {' to: 'Class ('.
		self assert: 1 equals: writer poll size.
		SystemChangeNotifier flush.
		records := ((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each isOnDisk ].
		self assert: 1 equals: records size.
		self assert: #classOnDisk equals: records first kind.
		self deny: records first isReturned.
		self editOnDisk: 'Class (' to: 'Class {'.
		self assert: #() asArray equals: writer poll.
		SystemChangeNotifier flush.
		records := ((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each isOnDisk ].
		self assert: 2 equals: records size.
		self assert: records last isReturned.
		self assert: #classOnDisk equals: records last kind.
		self assert: records last sourceText isNil ]
]

{ #category : #tests }
SourcesWriterTest >> testAReadOnlyProcessRefusesEveryChangeNamingTheWriter [
	"ADR-035 K6 (b) (slice WS-MV5): where another process writes the project, the check before every change answers readOnly naming it, and a write is refused by the host with the same words."
	self withProbe: [ | refusal answer |
		files readOnly: 'process 7 (manytalk mcp, over stdio)'.
		refusal := writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }.
		self assert: #readOnly equals: (refusal at: 1).
		self assert: ((refusal at: 2) includesSubstring: 'process 7 (manytalk mcp, over stdio) writes it').
		answer := writer syncPackage: 'Web-Tools'.
		self assert: #() asArray equals: (answer at: 1).
		self assert: (((answer at: 2) at: 1) includesSubstring: 'process 7') ]
]

{ #category : #tests }
SourcesWriterTest >> testTheFloorFollowsTheHostAndWaitsForATakeOversJournal [
	"ADR-035 K.7 (slice WS-MV10): every poll reads the floor again — a new writer named, then this process writing once it took writing over —, but while the host says takingOver (the take-over's change journal waits for the image) it still names the writer before and every write is refused; refloor reads it at once, and a file the writer before changed stays refused by its conflict: a write of it is refused by the host, the file never written over (the slice's review)."
	self withProbe: [ | var refusal floorNow answer |
		files readOnly: 'process 7 (manytalk mcp, over stdio)'.
		self assert: 'process 7 (manytalk mcp, over stdio)' equals: writer readOnly.
		files readOnly: 'process 8 (manytalk serve on port 8799)'.
		writer poll.
		refusal := writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }.
		self assert: #readOnly equals: (refusal at: 1).
		self assert: ((refusal at: 2) includesSubstring: 'process 8').
		files setAside: 'build/journal/previous/1'.
		files takeOver: true.
		writer poll.
		floorNow := writer hostFloor.
		self assert: 'process 8 (manytalk serve on port 8799)' equals: (floorNow at: 1).
		self assert: true equals: (floorNow at: 2).
		self assert: 'build/journal/previous/1' equals: (floorNow at: 3).
		self assert: #readOnly equals: ((writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }) at: 1).
		files journalStarted.
		self assert: nil equals: writer refloor.
		self assert: nil equals: (writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }).
		"The writer before changed the class's file: the compare refuses it until it is taken in."
		self editOnDisk: '^ #image' to: '^ #theirs'.
		refusal := writer refusalForTargets: { { #class. 'ToolSessionEditFixture' } }.
		self assert: #conflict equals: (refusal at: 1).
		answer := writer syncMethod: #toolWriterDisk side: #instance className: 'ToolSessionEditFixture' categories: #().
		self assert: #() asArray equals: (answer at: 1).
		self assert: ((answer at: 2) anySatisfy: [ :each | each includesSubstring: 'changed on disk since the image read or wrote it' ]).
		self assert: ((files textAt: self classFile) includesSubstring: '^ #theirs').
		self assert: 'process 7' equals: (SourcesWriter holderOf: 'process 7 (manytalk mcp, over stdio)').
		self assert: 'process 7' equals: (SourcesWriter holderOf: 'process 7 — manytalk serve on port 1').
		self assert: 'another process' equals: (SourcesWriter holderOf: 'another process') ]
]

{ #category : #tests }
SourcesWriterTest >> testAHeaderAndAMetadataReadAsTheyAreWritten [
	"The pieces code.loadFromDisk takes from a file: a header cut into its comment, the doubled quotes made single, and its definition; a chunk's category from its metadata, quoted or not; its source as the Tonel reader keeps it."
	| parts bytes split |
	parts := SourcesWriter commentAndDefinitionOf: '"A ""quoted"" comment"
Class {
	#name : #X
}'.
	self assert: 'A "quoted" comment' equals: (parts at: 1).
	self assert: 'Class {
	#name : #X
}' equals: (parts at: 2).
	self assert: nil equals: ((SourcesWriter commentAndDefinitionOf: 'Class { #name : #X }') at: 1).
	bytes := (self tonel: 'Class { #name : #X }

{ #category : #''a protocol'' }
X >> a [ ^ 1 ]

{ #category : #plain }
X >> b [ ^ 2 ]

X >> c [ ^ 3 ]
') utf8Encoded.
	split := writer chunksOf: bytes.
	self assert: #'a protocol' equals: (writer categoryOfChunk: ((split at: 2) at: 1) of: bytes).
	self assert: #plain equals: (writer categoryOfChunk: ((split at: 2) at: 2) of: bytes).
	self assert: nil equals: (writer categoryOfChunk: ((split at: 2) at: 3) of: bytes).
	self assert: 'a   ^ 1 ' equals: (writer sourceOfChunk: ((split at: 2) at: 1) of: bytes)
]

{ #category : #support }
SourcesWriterTest >> probeClassFile: aName methods: anInteger changing: anIndexOrNil [
	"A class file of aName, a class the image does not hold, with anInteger methods m1, m2, … — the one at anIndexOrNil answering otherwise."
	| out |
	out := StringBuilder new.
	out nextPutAll: 'Class {'; lf; tab; nextPutAll: '#name : #'; nextPutAll: aName; nextPut: $,; lf;
		tab; nextPutAll: '#superclass : #IdentityObject,'; lf; tab; nextPutAll: '#category : ''Web-Tools'''; lf; nextPutAll: '}'; lf.
	1 to: anInteger do: [ :i |
		out lf; nextPutAll: '{ #category : #probe }'; lf; nextPutAll: aName; nextPutAll: ' >> m'; nextPutAll: i printString; nextPutAll: ' ['; lf;
			tab; nextPutAll: '^ '; nextPutAll: (i = anIndexOrNil ifTrue: [ i + 1000 ] ifFalse: [ i ]) printString; lf; nextPutAll: ']'; lf ].
	^ out contents
]

{ #category : #tests }
SourcesWriterTest >> testTheComparisonIsLinearInAFilesMethodsAndNotRedone [
	"The review of slice WS-MV5, M2, by operation counts (no timed runs): one method edited on disk in a file of 50 methods is compared in steps linear in them — each chunk filed once, each key compared once, not a chunk searched per key: at most 4n + 20, where quadratic would be about n squared —, and a poll that finds the file at the same hashes and the image's code unchanged compares nothing again. Fifty, not more: the probe's selectors are new to the image, and interning a new Symbol shifts the sorted symbol table's later entries (ADR-023 D.3), stores with no allocation between them that under the verifying build's GC stress fall into one interval of barrier-verify's log (ADR-033 B.8) — 300 overflowed it, 100 filled two thirds."
	| n path var before steps targets |
	n := 50.
	path := '/sources/Web-Tools/SourcesWriterBigProbe.class.st'.
	files at: path put: (self probeClassFile: 'SourcesWriterBigProbe' methods: n changing: nil).
	files takeBases.
	files at: path put: (self probeClassFile: 'SourcesWriterBigProbe' methods: n changing: 7).
	before := writer compareSteps.
	targets := ((writer poll at: 1) at: 3).
	steps := writer compareSteps - before.
	self assert: 1 equals: targets size.
	self assert: 'SourcesWriterBigProbe >> m7' equals: ((targets at: 1) at: 1).
	self assert: steps <= (4 * n + 20) description: 'linear steps, not quadratic: ', steps printString.
	self assert: steps >= n.
	before := writer compareSteps.
	writer poll; poll.
	self assert: 0 equals: writer compareSteps - before
]

{ #category : #support }
SourcesWriterTest >> stepsOfWriting: aNumber [
	"The steps of four writes for a class of aNumber methods: its file made, one method saved, all methods saved by name after
	their sources had changed on disk, and the header with every method."
	| steps |
	steps := OrderedCollection new.
	self owing: [ :packages :classes |
		| class name path count text |
		name := classes first.
		class := Smalltalk at: name.
		files := RecordingFiles new.
		writer := SourcesWriter on: '/sources' files: files.
		packages do: [ :each | writer syncPackage: each ].
		path := '/sources/', packages first asString, '/', name asString, '.class.st'.
		1 to: aNumber do: [ :index | self install: 'm', index printString, ' ^ ', index printString in: class classified: #probe ].
		count := [ :block | | before answer |
			before := writer compareSteps.
			answer := block value.
			self assert: #() asArray equals: (answer at: 2) asArray.
			steps add: writer compareSteps - before ].
		count value: [ writer syncClass: name categories: #() ].
		text := files textAt: path.
		self assert: (text includesSubstring: 'm', aNumber printString, ' [').
		self install: 'm1 ^ 100' in: class classified: #probe.
		count value: [ writer syncMethod: #m1 side: #instance className: name categories: #() ].
		self assert: ((files textAt: path) includesSubstring: '100').
		files at: path put: text.
		count value: [ writer sync: name packages: #() only: ((1 to: aNumber) collect: [ :index | { #instance. ('m', index printString) asSymbol } ]) asArray header: false ].
		self assert: ((files textAt: path) includesSubstring: '100').
		files at: path put: text.
		count value: [ writer syncClass: name categories: #() ].
		self assert: ((files textAt: path) includesSubstring: '100') ].
	^ steps asArray
]

{ #category : #tests }
SourcesWriterTest >> testAWriteIsLinearInTheMethodsOfTheClass [
	"A save into a class of 5,000 methods took 37 s, as all methods were gone through for each of its chunks. Twice the methods, a little more than twice
	the steps at most, by counts and not by time."
	| few many |
	few := self stepsOfWriting: 20.
	many := self stepsOfWriting: 40.
	few with: many do: [ :one :two |
		self assert: one >= 20.
		self assert: two <= (one * 2 + 10) description: one printString, ' and ', two printString ]
]

{ #category : #support }
SourcesWriterTest >> filesChanged: aNumber atOnce: anInteger [
	"The paths of aNumber files, in order, each of which differs from its base in one method; a poll may name anInteger of them."
	| paths |
	paths := (1 to: aNumber) collect: [ :i | 'Web-Tools/SourcesWriterProbe', i printString, '.class.st' ].
	#(nil 1) do: [ :changing |
		paths doWithIndex: [ :path :i |
			files at: '/sources/', path put: (self probeClassFile: 'SourcesWriterProbe', i printString methods: 2 changing: changing) ].
		changing isNil ifTrue: [ files takeBases ] ].
	files pathsAtOnce: anInteger.
	^ paths asArray
]

{ #category : #tests }
SourcesWriterTest >> testMoreFilesThanTheHostTakesAtOnceAreAskedForInPortions [
	"A checkout can change more files than the host takes in one list: all are compared, announced in the order of their
	paths, whether the poll names them or not. One that is back at its base is forgotten, and no other."
	| paths var polled |
	paths := self filesChanged: 5 atOnce: 2.
	{ nil. paths reversed asReadOnlyCopy } do: [ :named | | seq |
		writer := SourcesWriter on: '/sources' files: files.
		seq := SystemChangeNotifier latestSeq.
		polled := writer diskChangesOf: named.
		self assert: paths equals: (polled collect: [ :entry | entry at: 1 ]) asArray.
		self assert: #(1 1 1 1 1) asArray equals: (polled collect: [ :entry | (entry at: 3) size ]) asArray.
		SystemChangeNotifier flush.
		self
			assert: #('SourcesWriterProbe1' 'SourcesWriterProbe2' 'SourcesWriterProbe3' 'SourcesWriterProbe4' 'SourcesWriterProbe5') asArray
			equals: ((((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each kind == #methodOnDisk ])
				collect: [ :each | each className asString ]) asArray ].
	files at: '/sources/', (paths at: 3) put: (self probeClassFile: 'SourcesWriterProbe3' methods: 2 changing: nil).
	polled := writer diskChangesOf: paths asReadOnlyCopy.
	self assert: (paths copyWithout: (paths at: 3)) equals: (polled collect: [ :entry | entry at: 1 ]) asArray.
	self assert: #(1 1 1 1) asArray equals: (polled collect: [ :entry | (entry at: 3) size ]) asArray
]

{ #category : #tests }
SourcesWriterTest >> testAPortionWithoutAnAnswerLosesNothing [
	"Asked for its texts, a portion without an answer leaves its own files to the next poll. Asked which files differ, it
	leaves everything as it was: a file that nobody has asked for is not back at its base."
	| paths var polled |
	paths := self filesChanged: 5 atOnce: 2.
	files refusePollOf: (paths at: 3) texts: true.
	self assert: { paths at: 1. paths at: 2. paths at: 5 } equals: (writer poll collect: [ :entry | entry at: 1 ]) asArray.
	files refusePollOf: nil texts: true.
	polled := writer poll.
	self assert: paths equals: (polled collect: [ :entry | entry at: 1 ]) asArray.
	files refusePollOf: (paths at: 5) texts: false.
	files at: '/sources/', (paths at: 1) put: (self probeClassFile: 'SourcesWriterProbe1' methods: 2 changing: nil).
	self assert: polled equals: (writer diskChangesOf: paths asReadOnlyCopy).
	files refusePollOf: nil texts: false.
	self
		assert: (paths copyFrom: 2 to: 5)
		equals: ((writer diskChangesOf: paths asReadOnlyCopy) collect: [ :entry | entry at: 1 ]) asArray
]

{ #category : #tests }
SourcesWriterTest >> testAPollHandsOverAFewFilesAndComparesTheRestLater [
	"The review of slice WS-MV5, M2: the host hands over the texts of a few files a poll (here one), the others deferred — listed, refusing their writes, compared at a later poll —, so that a poll's work is bounded; a file compared before costs nothing at the next."
	| a b var first var second |
	a := '/sources/Web-Tools/SourcesWriterProbeA.class.st'.
	b := '/sources/Web-Tools/SourcesWriterProbeB.class.st'.
	files at: a put: (self probeClassFile: 'SourcesWriterProbeA' methods: 2 changing: nil).
	files at: b put: (self probeClassFile: 'SourcesWriterProbeB' methods: 2 changing: nil).
	files takeBases.
	files textFiles: 1.
	files at: a put: (self probeClassFile: 'SourcesWriterProbeA' methods: 2 changing: 1).
	files at: b put: (self probeClassFile: 'SourcesWriterProbeB' methods: 2 changing: 2).
	first := writer poll.
	self assert: 2 equals: first size.
	self assert: #(1 0) asArray equals: (first collect: [ :entry | (entry at: 3) size ]) asArray.
	self assert: (writer refusalForTargets: { { #class. 'SourcesWriterProbeB' } }) notNil.
	second := writer poll.
	self assert: #(1 1) asArray equals: (second collect: [ :entry | (entry at: 3) size ]) asArray
]

{ #category : #tests }
SourcesWriterTest >> testPackagesWhoseNamesBeginAlikeKeepTheirMethodsApart [
	"*Web-Server-Near-probe is Web-Server-Near's as soon as there is such a package, and not Web-Server's protocol Near-probe: in the export and in the files that a save writes. Until then the one package took the other's methods along, and the next build found two definitions."
	| near session serverFile nearFile |
	near := #'Web-Server-Near'.
	serverFile := '/sources/Web-Server/ToolSessionEditFixture.extension.st'.
	nearFile := '/sources/Web-Server-Near/ToolSessionEditFixture.extension.st'.
	session := ToolSession on: nil.
	files at: self classFile put: self fixtureFile.
	PackageManager apply: (PackageDefinition name: near requires: #() comment: 'A scratch package of SourcesWriterTest.').
	[ self install: 'toolWriterMoved
	^ #server' in: ToolSessionEditFixture classified: #'*Web-Server-probe'.
	self install: 'toolWriterNear
	^ #near' in: ToolSessionEditFixture classified: #'*Web-Server-Near-probe'.
	self assert: 'Web-Server-Near' equals: (session extensionPackageOf: #'*Web-Server-Near-probe').
	self assert: 'Web-Server' equals: (session extensionPackageOf: #'*Web-Server-probe').
	self deny: ((session tonelOfExtensionsOf: ToolSessionEditFixture inPackage: 'Web-Server') includesSubstring: 'toolWriterNear').
	self deny: ((session tonelOfExtensionsOf: ToolSessionEditFixture inPackage: 'Web-Server-Near') includesSubstring: 'toolWriterMoved').
	writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
	writer syncMethod: #toolWriterNear side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: ((files textAt: serverFile) includesSubstring: '#server').
	self deny: ((files textAt: serverFile) includesSubstring: 'toolWriterNear').
	self assert: ((files textAt: nearFile) includesSubstring: '#near').
	self deny: ((files textAt: nearFile) includesSubstring: 'toolWriterMoved') ]
		ensure: [
			#(#toolWriterMoved #toolWriterNear) do: [ :each | (ToolSessionEditFixture includesSelector: each) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: each ] ].
			PackageManager apply: (PackageRemoval name: near) ifRefused: [ :each | nil ] ]
]

{ #category : #tests }
SourcesWriterTest >> testAMethodWhoseStarNamesTheClasssOwnPackageIsInItsExtensionFile [
	"A class moved into the package that extended it has such methods. They stay in the extension file, once, for the writer and for an export."
	| extensionFile |
	extensionFile := '/sources/Web-Tools/ToolSessionEditFixture.extension.st'.
	files at: self classFile put: self fixtureFile.
	[ | exported |
	self install: 'toolWriterMoved
	^ #own' in: ToolSessionEditFixture classified: #'*Web-Tools-own'.
	self assert: #('Web-Tools/ToolSessionEditFixture.extension.st') asArray equals: ((writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #()) at: 1).
	self assert: (files textAt: self classFile) equals: self fixtureFile.
	self assert: ((files textAt: extensionFile) includesSubstring: '#own').
	exported := (ToolSession on: nil) extensionFilesOfPackage: 'Web-Tools'.
	self assert: (files textAt: extensionFile) equals: ((exported detect: [ :each | (each at: 'path') = 'Web-Tools/ToolSessionEditFixture.extension.st' ]) at: 'tonel') ]
		ensure: [ (ToolSessionEditFixture includesSelector: #toolWriterMoved) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #toolWriterMoved ] ]
]

{ #category : #tests }
SourcesWriterTest >> testTheExportHasNoFileOfAnOldVersion [
	"A class with another package's method gets a new version: the package's export has one file for it, with what the class has now, and none once the class is gone."
	self owing: [ :packages :classes |
		| name files save |
		name := classes last.
		files := [ ((ToolSession on: nil) extensionFilesOfPackage: packages last asString) collect: [ :each | each at: 'path' ] ].
		save := [ :change | PackageManager apply: change ifRefused: [ :refusal | self fail: refusal text ] ].
		self assert: #() asArray equals: files value.
		save value: (MethodSave className: name side: #instance source: 'added ^ 1' category: '*', packages last asString, '-x' epoch: nil).
		self assert: { packages last asString, '/', name asString, '.extension.st' } equals: files value.
		save value: (ClassSave package: packages first definition: (self oweHeaderOf: name) comment: 'c1' newVersion: true methods: #()).
		self assert: { packages last asString, '/', name asString, '.extension.st' } equals: files value.
		save value: (MethodRemoval className: name side: #instance selector: #added).
		self assert: #() asArray equals: files value ]
]

{ #category : #tests }
SourcesWriterTest >> testAMethodThatNoFileHoldsIsSaid [
	"The last net: by whatever way a method came into the image, a file that is written says of the class's methods which are in none. Here one that was installed without PackageManager."
	| confined |
	files at: self classFile put: self fixtureFile.
	confined := SourcesWriter on: '/sources' files: files applicationPackages: #(#'Web-Tools').
	[ | var answer |
	self install: 'toolWriterMoved
	^ #lost' in: ToolSessionEditFixture classified: #'*Nowhere-x'.
	answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #('ToolSessionEditFixture >> toolWriterMoved is in no file and would be gone after a restart: its category `*Nowhere-x` names no package that the image has (capitals count). Save it in a category of a package of yours') asArray equals: (answer at: 2).
	answer := writer syncClass: 'ToolSessionEditFixture' categories: #().
	self assert: 1 equals: (answer at: 2) size.
	"Another method of the class says nothing of it."
	answer := writer syncMethod: #original side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #() asArray equals: (answer at: 2).
	"Under a project neither are the kernel's files written."
	self install: 'toolWriterMoved
	^ #lost' in: ToolSessionEditFixture classified: #'*Kernel-Actors-x'.
	answer := confined syncClass: 'ToolSessionEditFixture' categories: #().
	self assert: 1 equals: (answer at: 2) size.
	self assert: (((answer at: 2) at: 1) includesSubstring: 'names Kernel-Actors, a package of the kernel, whose files a project never writes').
	self assert: #() asArray equals: ((writer syncClass: 'ToolSessionEditFixture' categories: #()) at: 2) ]
		ensure: [ (ToolSessionEditFixture includesSelector: #toolWriterMoved) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #toolWriterMoved ] ]
]

{ #category : #tests }
SourcesWriterTest >> testAFileIsNeverWrittenBesideAMissingPackageFile [
	"An evaluation that defines a package writes no file. The first class saved in it took its folder without a package.st, which no build reads: it gets one. And where somebody removed the package.st of a package that the image was built with, the host refuses the class's file, and the warning says what to do."
	| package var answer |
	package := ('WriterTest', (Array new: 1) identityHash printString) asSymbol.
	[ PackageManager apply: (PackageDefinition name: package requires: #(#'Web-Tools') comment: 'A scratch package of SourcesWriterTest.').
	self install: 'toolWriterMoved
	^ #moved' in: ToolSessionEditFixture classified: ('*', package) asSymbol.
	answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: { package, '/package.st'. package, '/ToolSessionEditFixture.extension.st' } equals: (answer at: 1).
	self assert: ((files textAt: '/sources/', package, '/package.st') includesSubstring: '#requires : [ #''Web-Tools'' ]') ]
		ensure: [
			(ToolSessionEditFixture includesSelector: #toolWriterMoved) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #toolWriterMoved ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :each | nil ] ].
	self assert: 'notWritten: its folder has no package.st, and no build would read it. Put the package.st back, and save again' equals: (writer reasonOfRefusal: (Error new messageText: 'refused'; yourself) of: 'Web-Tools/Order.class.st').
	#('Läden' 'Shop X') do: [ :each |
		self assert: 'notWritten: the tools write packages whose names have the letters A to Z and a to z, digits, - and _, and no - in front. Give the package such a name, in its package.st, for its folder and behind the star of its categories' equals: (writer reasonOfRefusal: (Error new messageText: 'refused'; yourself) of: each, '/Order.class.st') ].
	files at: '/sources/Web-Tools/package.st' put: 'Package { #name : #''Web-Tools'' }'.
	self assert: 'refused' equals: (writer reasonOfRefusal: (Error new messageText: 'refused'; yourself) of: 'Web-Tools/Order.class.st')
]

{ #category : #tests }
SourcesWriterTest >> testThePackagesThatAPackageRequiresAreWrittenBeforeIt [
	"An evaluation defines one package and then another that requires it, and writes neither. The first method saved in the second one brought its package.st alone, which required a package that no build found, and the project did not start any more."
	| number first second third var answer |
	number := (Array new: 1) identityHash printString.
	first := ('WriterFirst', number) asSymbol.
	second := ('WriterSecond', number) asSymbol.
	third := ('WriterThird', number) asSymbol.
	[ PackageManager apply: (PackageDefinition name: first requires: #(#'Web-Tools') comment: nil).
	PackageManager apply: (PackageDefinition name: second requires: { first } comment: nil).
	PackageManager apply: (PackageDefinition name: third requires: { second. first } comment: nil).
	files refuse: '/sources/', first, '/package.st'.
	answer := writer syncPackage: third.
	self assert: #() asArray equals: (answer at: 1).
	self assert: 3 equals: (answer at: 2) size.
	self assert: third, '/package.st was not written: the package requires ', second, ', ', first, ', and with no package.st of those no build would take the project' equals: (answer at: 2) last.
	files accept: '/sources/', first, '/package.st'.
	self install: 'toolWriterMoved
	^ #moved' in: ToolSessionEditFixture classified: ('*', third) asSymbol.
	answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: { first, '/package.st'. second, '/package.st'. third, '/package.st'. third, '/ToolSessionEditFixture.extension.st' } equals: (answer at: 1).
	self assert: #() asArray equals: (answer at: 2) ]
		ensure: [
			(ToolSessionEditFixture includesSelector: #toolWriterMoved) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #toolWriterMoved ].
			{ third. second. first } do: [ :each | PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #support }
SourcesWriterTest >> moveFrom: aCategory to: anotherCategory text: aString during: aBlock [
	"aBlock with toolWriterMoved written in aCategory and then changed in the image to aString, in anotherCategory, but not yet written: aBlock writes it. One file is the class's own, the other Web-Server's."
	files at: self classFile put: self fixtureFile.
	files at: '/sources/Web-Server/ToolSessionEditFixture.extension.st' put: 'Extension { #name : #ToolSessionEditFixture }
'.
	[ | before |
	self install: 'toolWriterMoved
	^ #before' in: ToolSessionEditFixture classified: aCategory.
	writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
	before := (ToolSession on: nil) extensionCategoriesOf: ToolSessionEditFixture.
	self install: aString in: ToolSessionEditFixture classified: anotherCategory.
	aBlock value: before ]
		ensure: [ #(#toolWriterMoved #toolWriterOther) do: [ :each | (ToolSessionEditFixture includesSelector: each) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: each ] ] ]
]

{ #category : #support }
SourcesWriterTest >> filesWithTheMethod [
	"The files of the sources that have toolWriterMoved, each with the text of its first line of code."
	^ (#('Web-Tools/ToolSessionEditFixture.class.st' 'Web-Server/ToolSessionEditFixture.extension.st') collect: [ :path |
		| text at |
		text := files textAt: '/sources/', path.
		at := text indexOfSubstring: 'toolWriterMoved ['.
		at = 0
			ifTrue: [ nil ]
			ifFalse: [ path -> (((text copyFrom: at to: text size) lines at: 2) trimBoth) ] ]) reject: [ :each | each isNil ]
]

{ #category : #tests }
SourcesWriterTest >> testAMethodIsInItsNewFileBeforeItLeavesTheOldOne [
	"Whatever file can't be written, and wherever the process ends, a method that is saved in another category is in a file: in both for a moment, never in none. Both ways, with its text and with another one."
	| own other |
	own := 'Web-Tools/ToolSessionEditFixture.class.st'.
	other := 'Web-Server/ToolSessionEditFixture.extension.st'.
	{ { #checks. #'*Web-Server'. own. other }. { #'*Web-Server'. #checks. other. own } } do: [ :row |
		#('#before' '#after') do: [ :text |
			| old new source |
			old := row at: 3.
			new := row at: 4.
			source := 'toolWriterMoved
	^ ', text.
			self moveFrom: (row at: 1) to: (row at: 2) text: source during: [ :before |
				| states answer |
				states := OrderedCollection new.
				files afterEachWrite: [ states add: self filesWithTheMethod ].
				answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: before.
				files afterEachWrite: nil.
				self assert: { new. old } equals: (answer at: 1).
				self assert: #() asArray equals: (answer at: 2).
				"The old one first, as it is: it can be written."
				self assert: { old -> '^ #before' } equals: states first asArray.
				self assert: 2 equals: (states at: 2) size.
				self assert: { new -> ('^ ', text) } equals: states last asArray.
				self assert: 3 equals: states size ].
			"The new file can't be written: the old one keeps the method as it was, and the next save of the class writes both."
			self moveFrom: (row at: 1) to: (row at: 2) text: source during: [ :before |
				| var answer |
				files refuse: '/sources/', new.
				answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: before.
				self assert: #() asArray equals: (answer at: 1).
				self assert: ((answer at: 2) anySatisfy: [ :each | each beginsWith: new, ' was not written' ]).
				self assert: ((answer at: 2) includes: 'ToolSessionEditFixture >> toolWriterMoved stays in ', old, ' as it was, until its new file is written').
				self assert: { old -> '^ #before' } equals: self filesWithTheMethod asArray.
				files accept: '/sources/', new.
				self install: 'toolWriterOther ^ 1' in: ToolSessionEditFixture classified: #checks.
				answer := writer syncMethod: #toolWriterOther side: #instance className: 'ToolSessionEditFixture' categories: #().
				self assert: #() asArray equals: (answer at: 2).
				self assert: { new -> ('^ ', text) } equals: self filesWithTheMethod asArray ].
			"The old one can't be: the new one waits, for no build takes a method from two files."
			self moveFrom: (row at: 1) to: (row at: 2) text: source during: [ :before |
				| var answer |
				files refuse: '/sources/', old.
				answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: before.
				self assert: #() asArray equals: (answer at: 1).
				self assert: ((answer at: 2) anySatisfy: [ :each | each beginsWith: old, ' was not written' ]).
				self assert: ((answer at: 2) includes: 'ToolSessionEditFixture >> toolWriterMoved stays in ', old, ' as it was, until its new file is written').
				self assert: { old -> '^ #before' } equals: self filesWithTheMethod asArray.
				self assert: #('ToolSessionEditFixture >> toolWriterMoved') asArray equals: writer owedTargets asArray.
				files accept: '/sources/', old.
				answer := writer syncMethod: #original side: #instance className: 'ToolSessionEditFixture' categories: #().
				self assert: { { new. old }. #() asArray } equals: { answer at: 1. answer at: 2 }.
				self assert: { new -> ('^ ', text) } equals: self filesWithTheMethod asArray ] ] ]
]

{ #category : #tests }
SourcesWriterTest >> testWhatCouldNotBeWrittenIsWrittenOrSaidWithTheNextSave [
	"A failed write was forgotten with its warning: the next save succeeded without the method. Here the next save is one of another class."
	| fixture var answer |
	fixture := '/sources/Web-Tools/RecordingFiles.class.st'.
	files at: fixture put: ((ToolSession on: nil) tonelOfClass: RecordingFiles).
	files at: self classFile put: self fixtureFile.
	files refuse: self classFile.
	[ | var said |
	self install: 'toolWriterMoved
	^ #owed' in: ToolSessionEditFixture classified: #checks.
	said := (writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #()) at: 2.
	self assert: 1 equals: said size.
	answer := writer syncMethod: #accept: side: #instance className: 'RecordingFiles' categories: #().
	self assert: { #() asArray. { 'From a save before this one: ', said first } } equals: { answer at: 1. answer at: 2 }.
	"A method that is removed is owed like one that is saved."
	self install: 'toolWriterOther ^ 1' in: ToolSessionEditFixture classified: #checks.
	writer syncMethod: #toolWriterOther side: #instance className: 'ToolSessionEditFixture' categories: #().
	files accept: self classFile.
	answer := writer syncMethod: #accept: side: #instance className: 'RecordingFiles' categories: #().
	self assert: { { 'Web-Tools/ToolSessionEditFixture.class.st' }. #() asArray } equals: { answer at: 1. answer at: 2 }.
	#('#owed' 'toolWriterOther') do: [ :each | self assert: ((files textAt: self classFile) includesSubstring: each) ].
	files refuse: self classFile.
	#(#toolWriterMoved #toolWriterOther) do: [ :each |
		ToolSessionEditFixture privateRemoveSelector: each.
		writer syncMethod: each side: #instance className: 'ToolSessionEditFixture' categories: #() ].
	files accept: self classFile.
	answer := writer syncPackage: 'Web-Tools'.
	self assert: #('Web-Tools/package.st' 'Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (answer at: 1).
	self assert: (files textAt: self classFile) equals: self fixtureFile.
	"Nothing is owed any more."
	self assert: { #() asArray. #() asArray } equals: (writer syncMethod: #accept: side: #instance className: 'RecordingFiles' categories: #()) asArray ]
		ensure: [ #(#toolWriterMoved #toolWriterOther) do: [ :each | (ToolSessionEditFixture includesSelector: each) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: each ] ] ]
]

{ #category : #tests }
SourcesWriterTest >> testAMethodWhoseNewCategoryHasNoFileStaysWhereItWas [
	"A method that some way has brought under a star which names no package, or one of the kernel's under a project, keeps its place in the file that has it."
	| confined |
	confined := SourcesWriter on: '/sources' files: files applicationPackages: #(#'Web-Tools').
	{ writer -> #'*Nowhere-x'. confined -> #'*Kernel-Actors-x' } do: [ :each |
		#(true false) do: [ :alone |
			files at: self classFile put: self fixtureFile.
			[ | answer |
			self install: 'toolWriterMoved
	^ #before' in: ToolSessionEditFixture classified: #checks.
			each key syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
			self install: 'toolWriterMoved
	^ #after' in: ToolSessionEditFixture classified: each value.
			answer := alone
				ifTrue: [ each key syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #() ]
				ifFalse: [ each key syncClass: 'ToolSessionEditFixture' categories: #() ].
			self assert: #('ToolSessionEditFixture >> toolWriterMoved stays in Web-Tools/ToolSessionEditFixture.class.st as it was, for no file of its new category is written') asArray equals: (answer at: 2).
			self assert: ((files textAt: self classFile) includesSubstring: '#before') ]
				ensure: [
					(ToolSessionEditFixture includesSelector: #toolWriterMoved) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #toolWriterMoved ].
					each key syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #() ] ] ]
]

{ #category : #tests }
SourcesWriterTest >> testTheLastTurnWritesWhatIsOwedOrNamesIt [
	"What is owed is named for image_info, and the end of the process tries it once more, and says once what is left."
	| said |
	said := 'Web-Tools/ToolSessionEditFixture.class.st was not written'.
	files at: self classFile put: self fixtureFile.
	#(true false) do: [ :again |
		[ | var answer |
		files refuse: self classFile.
		self install: 'toolWriterMoved
	^ #owed' in: ToolSessionEditFixture classified: #checks.
		self assert: #() asArray equals: writer owedTargets.
		writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: #().
		self assert: #('ToolSessionEditFixture >> toolWriterMoved') asArray equals: writer owedTargets.
		answer := writer writeOwed.
		self assert: #() asArray equals: (answer at: 1).
		self assert: (((answer at: 2) at: 1) beginsWith: said).
		again ifTrue: [ files accept: self classFile ].
		answer := writer writeOwedAtTheEnd.
		again
			ifTrue: [ self assert: { #('Web-Tools/ToolSessionEditFixture.class.st') asArray. #() asArray } equals: { answer at: 1. answer at: 2 } ]
			ifFalse: [
				self assert: (((answer at: 2) at: 1) beginsWith: 'The files do not have as the image had it: ToolSessionEditFixture >> toolWriterMoved. They stay as they are: ').
				self deny: (((answer at: 2) at: 2) includesSubstring: 'the image keeps the change').
				self assert: (((answer at: 2) at: 2) beginsWith: said) ].
		self assert: again equals: ((files textAt: self classFile) includesSubstring: '#owed').
		self assert: { #() asArray. #() asArray } equals: { writer owedTargets. writer writeOwedAtTheEnd at: 2 } ]
			ensure: [
				(ToolSessionEditFixture includesSelector: #toolWriterMoved) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #toolWriterMoved ].
				files at: self classFile put: self fixtureFile ] ]
]

{ #category : #tests }
SourcesWriterTest >> testAClassThatAnEvaluationDefinedIsWrittenBeforeWhatNeedsIt [
	"An evaluation's class definition writes no file. Its subclass's file and an extension file of it need that one, or no build takes the project: it is written first, and where it can't be, they are not written either and are owed."
	| shop more upper lower extension define |
	shop := #'Shop-probe'.
	more := #'More-probe'.
	upper := 'Shop-probe/UpperProbe.class.st'.
	lower := 'Shop-probe/LowerProbe.class.st'.
	extension := 'More-probe/UpperProbe.extension.st'.
	define := [ :name :superclass |
		PackageManager
			apply: (ClassSave package: shop definition: 'Class { #name : #', name, ', #superclass : #', superclass, ', #category : ''Shop-probe'' }' comment: nil)
			ifRefused: [ :refusal | self fail: refusal text ] ].
	[ | var answer said |
	PackageManager apply: (PackageDefinition name: shop requires: #(#'Kernel-Objects') comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ].
	PackageManager apply: (PackageDefinition name: more requires: { shop } comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ].
	define value: 'UpperProbe' value: 'IdentityObject'.
	define value: 'LowerProbe' value: 'UpperProbe'.
	files refuse: '/sources/', upper.
	answer := writer syncClass: 'LowerProbe' categories: #().
	self assert: #('Shop-probe/package.st') asArray equals: (answer at: 1).
	said := lower, ' was not written: UpperProbe, its superclass, is in no file, and no build would take the project'.
	self assert: ((answer at: 2) includes: said).
	self assert: #('the class LowerProbe' 'the class UpperProbe') asArray equals: writer owedTargets.
	self install: 'late
	^ 1' in: (Smalltalk at: #UpperProbe) classified: #'*More-probe'.
	answer := writer syncMethod: #late side: #instance className: 'UpperProbe' categories: #().
	self deny: ((answer at: 1) includes: extension).
	files accept: '/sources/', upper.
	answer := writer writeOwed.
	self assert: #() asArray equals: (answer at: 2).
	self assert: (Set withAll: { upper. lower. 'More-probe/package.st'. extension }) equals: (answer at: 1) asSet.
	self assert: ((files writes indexOf: '/sources/', upper) < (files writes indexOf: '/sources/', lower)).
	self assert: #() asArray equals: writer owedTargets.
	"Written once: the next save of the subclass leaves it alone, and one that somebody deleted is not written again."
	self assert: #() asArray equals: ((writer syncClass: 'LowerProbe' categories: #()) at: 1).
	files takeBases.
	files remove: '/sources/', upper.
	writer syncClass: 'LowerProbe' categories: #().
	self assert: #gone equals: ([ files read: '/sources/', upper ] on: Error do: [ :error | error return: #gone ]) ]
		ensure: [
			"The classes first: a package that has a method on another's class is not removed."
			#(#LowerProbe #UpperProbe) do: [ :each | PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ].
			{ more. shop } do: [ :each | PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ].
			SystemChangeNotifier flush ]
]

{ #category : #support }
SourcesWriterTest >> owing: aBlock [
	"Evaluate aBlock with a world in which much can be owed: three packages, two classes of the first, one under the other, and no file of them yet. It takes the packages' and the classes' names; all of it is gone afterwards."
	| packages classes |
	packages := #(#'Owe-probe' #'Owe-probe-more' #'Owe-other').
	classes := #(#OweUpper #OweLower).
	[ packages doWithIndex: [ :name :index |
		PackageManager apply: (PackageDefinition name: name requires: (index = 1 ifTrue: [ #(#'Kernel-Objects') ] ifFalse: [ { packages at: 1 } ]) comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ] ].
	classes do: [ :name | PackageManager apply: (ClassSave package: (packages at: 1) definition: (self oweHeaderOf: name) comment: 'c0') ifRefused: [ :refusal | self fail: refusal text ] ].
	aBlock value: packages value: classes ]
		ensure: [
			packages reverse do: [ :name |
				classes reverse do: [ :each | (Smalltalk includesKey: each) ifTrue: [
					{ Smalltalk at: each. Behavior classOf: (Smalltalk at: each) } do: [ :behavior |
						(Behavior selectorsOf: behavior) do: [ :selector | behavior privateRemoveSelector: selector ] ] ] ].
				name == (packages at: 1) ifTrue: [ classes reverse do: [ :each | PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ] ].
				PackageManager apply: (PackageRemoval name: name) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #support }
SourcesWriterTest >> oweHeaderOf: aName [
	^ 'Class { #name : #', aName, ', #superclass : #', (aName = #OweUpper ifTrue: [ 'IdentityObject' ] ifFalse: [ 'OweUpper' ]), ', #category : ''Owe-probe'' }'
]

{ #category : #support }
SourcesWriterTest >> lostIn: packages classes: classes selectors: selectors [
	"What the image has of owing:'s world and the files do not, or the other way round, and owedTargets does not name: each method in one file, its own, as the image has it; each comment in its file."
	| lost owed |
	lost := OrderedCollection new.
	owed := writer owedTargets.
	packages do: [ :name | | text |
		text := files textAt: '/sources/', name, '/package.st'.
		((text notNil and: [ text includesSubstring: (PackageManager packageNamed: name) comment ]) or: [ owed includes: 'the package ', name ]) ifFalse: [ lost add: name ] ].
	classes do: [ :name | | class var chunks |
		class := Smalltalk at: name.
		(owed includes: 'the class ', name) ifFalse: [
			chunks := OrderedCollection new.
			packages doWithIndex: [ :package :index |
				(index = 1 ifTrue: [ #('.class.st' '.extension.st') ] ifFalse: [ #('.extension.st') ]) do: [ :suffix | | path bytes |
					path := '/sources/', package, '/', name, suffix.
					bytes := [ files read: path ] on: Error do: [ :error | error return: nil ].
					bytes isNil ifFalse: [ ((writer chunksOf: bytes) at: 2) do: [ :each |
						chunks add: { each at: 4. each at: 5. suffix = '.class.st' ifTrue: [ nil ] ifFalse: [ package ]. each. bytes } ] ] ] ].
			(((files textAt: '/sources/', (packages at: 1), '/', name, '.class.st') ifNil: [ '' ]) includesSubstring: (Behavior commentOf: class))
				ifFalse: [ lost add: name ].
			#(#instance #class) do: [ :side | selectors do: [ :selector | | behavior method found |
				behavior := side == #class ifTrue: [ Behavior classOf: class ] ifFalse: [ class ].
				method := Behavior methodOf: behavior at: selector.
				found := chunks select: [ :each | (each at: 1) = side and: [ (each at: 2) = selector ] ].
				((method isNil
					ifTrue: [ found isEmpty ]
					ifFalse: [ found size = 1 and: [
						(found first at: 3) = (PackageManager packageOfCategory: method category) and: [
						writer chunk: (found first at: 4) of: (found first at: 5) holds: method ] ] ])
					or: [ owed includes: (Behavior nameOf: behavior) asString, ' >> ', selector ]) ifFalse: [ lost add: { name. side. selector. found size. method ifNotNil: [ :each | each category ] } ] ] ] ] ].
	^ lost asArray
]

{ #category : #tests }
SourcesWriterTest >> testASaveOwedBesideAMoveStaysOwed [
	"The old file of a method that moves can't be written, and lacked another one already: both are owed."
	self owing: [ :packages :classes | | path upper |
		path := '/sources/Owe-probe/OweUpper.class.st'.
		upper := Smalltalk at: #OweUpper.
		self install: 'mv
	^ 1' in: upper classified: #x.
		packages do: [ :each | writer syncPackage: each ].
		classes do: [ :each | writer syncClass: each categories: #() ].
		files refuse: path.
		self install: 'lost
	^ 2' in: upper classified: #x.
		writer syncMethod: #lost side: #instance className: 'OweUpper' categories: #().
		self install: 'mv
	^ 1' in: upper classified: #'*Owe-other-y'.
		writer syncMethod: #mv side: #instance className: 'OweUpper' categories: #().
		self assert: #('OweUpper >> lost' 'OweUpper >> mv') asArray equals: writer owedTargets asArray sorted.
		"The folder can be written again between the two times that the file is tried."
		files afterEachWrite: [ files accept: path ].
		writer writeOwed.
		files afterEachWrite: nil.
		files accept: path.
		writer writeOwed.
		self assert: #() asArray equals: (self lostIn: packages classes: classes selectors: #(#mv #lost)).
		self assert: ((files textAt: path) includesSubstring: '^ 2') ]
]

{ #category : #tests }
SourcesWriterTest >> testADefinitionStaysOwedWhenItsPackageStComesBack [
	"The package.st can't be written, somebody edits it and puts it back: it lacks the definition still."
	self owing: [ :packages :classes | | path base |
		path := '/sources/Owe-other/package.st'.
		packages do: [ :each | writer syncPackage: each ].
		files takeBases.
		base := files textAt: path.
		files refuse: path.
		PackageManager apply: (PackageDefinition redefining: #'Owe-other' requires: #(#'Owe-probe') comment: 'Another one.') ifRefused: [ :refusal | self fail: refusal text ].
		writer syncPackage: #'Owe-other'.
		self assert: #('the package Owe-other') asArray equals: writer owedTargets.
		files at: path put: base, '
'.
		files at: path put: '"Edited." ', base.
		writer poll.
		files at: path put: base.
		writer poll.
		self assert: #('the package Owe-other') asArray equals: writer owedTargets.
		files accept: path.
		writer writeOwed.
		self assert: ((files textAt: path) includesSubstring: 'Another one.').
		self assert: #() asArray equals: writer owedTargets ]
]

{ #category : #tests }
SourcesWriterTest >> testWhatIsSavedIsInAFileOrIsNamed [
	1 to: 3 do: [ :seed | self saveAtRandom: seed steps: 25 ]
]

{ #category : #support }
SourcesWriterTest >> saveAtRandom: seed steps: count [
	"Saves, moves, removals, comments and packages in a random order, while files can't be written by turns, also between the two writes of a move: after each step every method is in its file, and in no other, or is named as owed. Once all can be written, nothing is owed and everything is there."
	self owing: [ :packages :classes |
		| random selectors categories paths toggle pick |
		files := RecordingFiles new.
		writer := SourcesWriter on: '/sources' files: files.
		random := Random seed: seed.
		pick := [ :things | things at: (random nextInt: things size) ].
		selectors := #(#a #b #c #d).
		categories := #(#x #y #'*Owe-other' #'*Owe-probe-more-z' #'*Owe-probe-own').
		paths := #('Owe-probe/OweUpper.class.st' 'Owe-probe/OweLower.class.st' 'Owe-probe/OweUpper.extension.st' 'Owe-other/OweUpper.extension.st' 'Owe-other/OweLower.extension.st' 'Owe-probe-more/OweUpper.extension.st' 'Owe-probe/package.st' 'Owe-other/package.st').
		toggle := [ | path |
			path := '/sources/', (pick value: paths).
			(random nextInt: 2) = 1 ifTrue: [ files refuse: path ] ifFalse: [ files accept: path ] ].
		packages do: [ :each | writer syncPackage: each ].
		classes do: [ :each | writer syncClass: each categories: #() ].
		files afterEachWrite: [ (random nextInt: 3) = 1 ifTrue: [ toggle value ] ].
		1 to: count do: [ :step | | kind name side behavior selector before |
			kind := random nextInt: 12.
			name := pick value: classes.
			side := pick value: #(#instance #instance #class).
			behavior := side == #class ifTrue: [ Behavior classOf: (Smalltalk at: name) ] ifFalse: [ Smalltalk at: name ].
			selector := pick value: selectors.
			before := Behavior methodOf: behavior at: selector.
			kind <= 6 ifTrue: [
				self install: selector, '
	^ ', step printString in: behavior classified: (pick value: categories) ].
			(kind between: 7 and: 8) ifTrue: [ before isNil ifFalse: [ behavior privateRemoveSelector: selector ] ].
			kind <= 8 ifTrue: [ writer syncMethod: selector side: side className: name categories: (before isNil ifTrue: [ #() ] ifFalse: [ { before category } ]) ].
			kind = 9 ifTrue: [
				PackageManager apply: (ClassUpdate className: name definition: (self oweHeaderOf: name) comment: 'c', step printString, '.') ifRefused: [ :refusal | self fail: refusal text ].
				writer syncClass: name categories: #() ].
			kind = 10 ifTrue: [ | package |
				package := pick value: packages.
				PackageManager apply: (PackageDefinition redefining: package requires: (PackageManager packageNamed: package) requires comment: 'p', step printString, '.') ifRefused: [ :refusal | self fail: refusal text ].
				writer syncPackage: package ].
			kind > 10 ifTrue: [ toggle value ].
			self assert: { seed. step. #() asArray } equals: { seed. step. self lostIn: packages classes: classes selectors: selectors } ].
		files afterEachWrite: nil.
		paths do: [ :each | files accept: '/sources/', each ].
		self assert: #() asArray equals: (writer writeOwed at: 2).
		self assert: #() asArray equals: writer owedTargets.
		self assert: { seed. #() asArray } equals: { seed. self lostIn: packages classes: classes selectors: selectors } ]
]

{ #category : #tests }
SourcesWriterTest >> testASuperclassWrittenForItsSubclassStaysOwedWhatItWas [
	"The superclass's file is gone, and a method of it still has to leave an extension file: written first for its subclass's sake, it is brought there too."
	self owing: [ :packages :classes | | upper |
		upper := Smalltalk at: #OweUpper.
		packages do: [ :each | writer syncPackage: each ].
		self install: 'mv
	^ 1' in: upper classified: #'*Owe-other-y'.
		writer syncClass: 'OweUpper' categories: #().
		files remove: '/sources/Owe-probe/OweUpper.class.st'.
		files refuse: '/sources/Owe-probe/OweUpper.class.st'.
		self install: 'mv
	^ 1' in: upper classified: #x.
		writer syncMethod: #mv side: #instance className: 'OweUpper' categories: #(#'*Owe-other-y').
		"All of it: there is no file of the class."
		self assert: #('the class OweUpper') asArray equals: writer owedTargets.
		files accept: '/sources/Owe-probe/OweUpper.class.st'.
		writer syncClass: 'OweLower' categories: #().
		self assert: #() asArray equals: writer owedTargets.
		self assert: #() asArray equals: (self lostIn: packages classes: classes selectors: #(#mv)) ]
]

{ #category : #tests }
SourcesWriterTest >> testAClassThatIsGoneIsNotWritten [
	"A method in another package's file is owed when its class is removed. Something still reaches the class, so the image finds it by its name; but its method in a file would extend a class that no build knows, and the project would not start."
	#(true false) do: [ :told | self owing: [ :packages :classes | | extension lower var answer |
		files := RecordingFiles new.
		writer := SourcesWriter on: '/sources' files: files.
		extension := '/sources/Owe-other/OweLower.extension.st'.
		packages do: [ :each | writer syncPackage: each ].
		classes do: [ :each | writer syncClass: each categories: #() ].
		lower := Smalltalk at: #OweLower.
		files refuse: extension.
		self install: 'late
	^ 1' in: lower classified: #'*Owe-other'.
		writer syncMethod: #late side: #instance className: 'OweLower' categories: #().
		self assert: #('OweLower >> late') asArray equals: writer owedTargets.
		PackageManager apply: (ClassRemoval className: #OweLower) ifRefused: [ :refusal | self fail: refusal text ].
		self assert: (Smalltalk classNamed: #OweLower) notNil.
		"An evaluation that removes it tells the writer nothing."
		told ifTrue: [
			answer := writer classRemoved: 'OweLower' package: 'Owe-probe'.
			self assert: 1 equals: (answer at: 2) size ].
		self assert: #() asArray equals: writer owedTargets.
		files accept: extension.
		self assert: { #() asArray. #() asArray } equals: writer writeOwed asArray.
		self assert: nil equals: (files textAt: extension) ] ]
]

{ #category : #tests }
SourcesWriterTest >> testTheRemovalOfAClassNamesItsExtensionFilesToo [
	"Who deletes the class's file alone has an extension of a class that there is not, and no build takes that."
	self owing: [ :packages :classes | | answer |
		packages do: [ :each | writer syncPackage: each ].
		self install: 'late
	^ 1' in: (Smalltalk at: #OweLower) classified: #'*Owe-other'.
		writer syncClass: 'OweLower' categories: #().
		PackageManager apply: (ClassRemoval className: #OweLower) ifRefused: [ :refusal | self fail: refusal text ].
		answer := writer classRemoved: 'OweLower' package: 'Owe-probe'.
		self assert: #('Owe-probe/OweLower.class.st' 'Owe-other/OweLower.extension.st') asArray equals: ((answer at: 2) collect: [ :each | each copyFrom: 1 to: (each indexOf: $ ) - 1 ]) ]
]

{ #category : #'tests - disk changes' }
SourcesWriterTest >> testCopiesAmongManyFilesAreFoundInOneLook [
	"Of a hundred files taken in at once each is asked whether another file has a method of it too. The host goes over all files for an answer, so it is asked once, and a file is read only where a class has more than one."
	| names other asked sentences |
	names := #(#ToolSession #SourcesWriter #RecordingFiles #ToolSessionEditFixture).
	names do: [ :name | files at: '/sources/Web-Tools/', name asString, '.class.st' put: 'Class { #name : #', name asString, ' }' ].
	other := 'Extension { #name : #ToolSessionEditFixture }

{ #category : #''*Web-Server'' }
ToolSessionEditFixture >> copied [
	^ 1
]
'.
	files
		at: '/sources/Web-Tools/package.st' put: 'Package { #name : #''Web-Tools'' }';
		at: '/sources/Web-Server/package.st' put: 'Package { #name : #''Web-Server'' }';
		at: '/sources/Web-Tools/ToolSessionEditFixture.extension.st' put: other;
		at: '/sources/Web-Server/ToolSessionEditFixture.extension.st' put: other.
	files takeBases.
	asked := files reads size.
	sentences := writer twinsOf: (names collect: [ :name | 'Web-Tools/', name asString, '.class.st' ]), #('Web-Tools/ToolSessionEditFixture.extension.st').
	self assert: #('Web-Tools/ToolSessionEditFixture.extension.st') asArray equals: sentences keys asArray.
	self assert: ((sentences at: 'Web-Tools/ToolSessionEditFixture.extension.st') first beginsWith: 'ToolSessionEditFixture >> copied is in two files now, Web-Tools/ToolSessionEditFixture.extension.st and Web-Server/ToolSessionEditFixture.extension.st').
	"The three files of the one class, and whether their two folders have a package.st."
	self assert: files reads size - asked <= 6 description: (files reads copyFrom: asked + 1 to: files reads size) printString
]

{ #category : #'tests - disk changes' }
SourcesWriterTest >> testAHeaderInAnotherFormIsNoChange [
	"A class whose header on disk says what the image has in another form, its keys in another order and the category as a Symbol, doesn't differ: after it was taken in from the disk it counted as differing for ever, and every save of the class was refused. One that says something else does."
	self withProbe: [
		| other header |
		header := [ :keys | '"Another comment."
Class {
	#category : #''Web-Tools'',
	#superclass : #IdentityObject,
', keys, '	#name : #ToolSessionEditFixture
}' ].
		other := [ :keys | | text |
			text := files textAt: self classFile.
			(header value: keys), (text copyFrom: (text indexOfSubstring: '{ #category : ') - 2 to: text size) ].
		self assert: (ClassDefinitionReader read: (header value: '')) superclassName equals: #IdentityObject.
		files at: self classFile put: (other value: '').
		self assert: #(#disk) asArray equals: ((((writer poll) at: 1) at: 3) collect: [ :each | each at: 6 ]) asArray.
		self assert: (writer header: (header value: '') says: '"Another comment."
Class {
	#name : #ToolSessionEditFixture,
	#superclass : #IdentityObject,
	#category : ''Web-Tools''
}' in: nil).
		self deny: (writer header: (header value: '') says: (header value: '	#instVars : [ ''more'' ],
') in: nil).
		#(#('	#package : #''Web-Tools'',
	#tag : ''a'',
' true) #('	#package : #''Mcp-Server'',
' false) #('	#instVar : [ ''a'' ],
' false)) do: [ :each |
			self assert: (writer header: (header value: '') says: (header value: each first) in: #'Web-Tools') = each last description: each first ].
		self deny: (writer header: (header value: '') says: 'Class {' in: nil) ]
]

{ #category : #'tests - disk changes' }
SourcesWriterTest >> testADictionaryThatNoBuildReadsIsNoChangeToTakeIn [
	"{#category:#x} before a method, where the colon is a part of the key: the builder doesn't read the file, so nothing of it is offered but the file, which somebody has to mend. Its method would come in without a category otherwise. With a space it reads."
	| var target |
	#('{#category:#x}' '{ #category : 5 }' '{ #category : #x, #category : #y }') do: [ :line |
		target := self targetsOfFixtureWith: line, (String with: Character lf), 'ToolSessionEditFixture >> another [ ^ 1 ]'.
		self assert: (target collect: [ :each | each at: 2 ]) asArray equals: #(#file) asArray ].
	target := self targetsOfFixtureWith: '{#category :#x}', (String with: Character lf), 'ToolSessionEditFixture >> another [ ^ 1 ]'.
	self assert: (target collect: [ :each | { each at: 2. each at: 8 } ]) asArray equals: { { #method. #x } }.
	target := self targetsOfFixtureWith: 'ToolSessionEditFixture >> another [ ^ 1 ]'.
	self assert: (target collect: [ :each | { each at: 2. each at: 8 } ]) asArray equals: { { #method. nil } }
]

{ #category : #support }
SourcesWriterTest >> targetsOfFixtureWith: aString [
	"What differs in the fixture's file with aString after its last method."
	| text |
	text := (ToolSession on: nil) tonelOfClass: ToolSessionEditFixture.
	^ writer classTargetsOf: 'ToolSessionEditFixture' kind: #class package: 'Web-Tools' base: text disk: text, (String with: Character lf), aString path: 'Web-Tools/ToolSessionEditFixture.class.st'
]

{ #category : #support }
SourcesWriterTest >> withShopCore: aBlock [
	"Evaluate aBlock with the package Shop, which has Object-like methods of ToolSessionEditFixture in a file under `*Shop-Core-x` and `*Shop-x`, and Shop-Core, defined since: nobody has saved the first method again, and it is that one's now. Its values are the two packages' names and a block that installs a method and saves it, given its selector and category."
	| shop core save |
	self setUp.
	shop := 'WriterShop', (Array new: 1) identityHash printString.
	core := shop, '-Core'.
	save := [ :selector :category |
		self install: selector, '
	^ #', selector in: ToolSessionEditFixture classified: category asSymbol.
		writer syncMethod: selector asSymbol side: #instance className: 'ToolSessionEditFixture' categories: { category } ].
	[ PackageManager apply: (PackageDefinition name: shop asSymbol requires: #(#'Web-Tools') comment: 'A probe.').
	self assert: #() asArray equals: ((save value: 'toolEarly' value: '*', core, '-x') at: 2) asArray.
	self assert: #() asArray equals: ((save value: 'toolPlain' value: '*', shop, '-x') at: 2) asArray.
	files takeBases.
	PackageManager apply: (PackageDefinition name: core asSymbol requires: { shop asSymbol } comment: 'A probe.').
	aBlock value: shop value: core value: save ]
		ensure: [
			#(#toolEarly #toolPlain #toolLate) do: [ :each | (ToolSessionEditFixture includesSelector: each) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: each ] ].
			{ core. shop } do: [ :each | PackageManager apply: (PackageRemoval name: each asSymbol) ifRefused: [ :refusal | nil ] ].
			SystemChangeNotifier flush ]
]

{ #category : #support }
SourcesWriterTest >> extensionIn: aPackageName has: aSelector [
	"Whether the package's file of ToolSessionEditFixture has the method."
	^ ((files textAt: '/sources/', aPackageName, '/ToolSessionEditFixture.extension.st') ifNil: [ '' ]) includesSubstring: '>> ', aSelector, ' ['
]

{ #category : #tests }
SourcesWriterTest >> testNoMethodIsWrittenIntoASecondFile [
	"Shop-Core is defined while Shop has a method in `*Shop-Core-x`, which is Shop-Core's from then on, and lies in Shop's file. The next save into that category wrote both into Shop-Core's, and no build took the project. Shop's goes over with the save: into the new file first, then out of the old one."
	self withShopCore: [ :shop :core :save | | answer |
		answer := save value: 'toolLate' value: '*', core, '-x'.
		self assert: { core, '/package.st'. core, '/ToolSessionEditFixture.extension.st'. shop, '/ToolSessionEditFixture.extension.st' } equals: (answer at: 1) asArray.
		self assert: { 'ToolSessionEditFixture >> toolEarly went with this save from ', shop, '/ToolSessionEditFixture.extension.st to ', core, '/ToolSessionEditFixture.extension.st, where its category puts it' } equals: (answer at: 2) asArray.
		self assert: { true. true. false. true } equals: { self extensionIn: core has: 'toolEarly'. self extensionIn: core has: 'toolLate'. self extensionIn: shop has: 'toolEarly'. self extensionIn: shop has: 'toolPlain' }.
		self assert: #() asArray equals: writer owedTargets asArray.
		self assert: #() asArray equals: ((save value: 'toolLate' value: '*', core, '-x') at: 2) asArray ].
	"The method itself is saved: it goes as any that changes its file."
	self withShopCore: [ :shop :core :save |
		self assert: 3 equals: ((save value: 'toolEarly' value: '*', core, '-x') at: 1) size.
		self assert: { true. false. true } equals: { self extensionIn: core has: 'toolEarly'. self extensionIn: shop has: 'toolEarly'. self extensionIn: shop has: 'toolPlain' } ].
	"Whatever goes into Shop-Core first: once it has a package.st, no build takes its method from Shop's folder."
	self withShopCore: [ :shop :core :save | | answer |
		answer := writer syncPackage: core.
		self assert: 3 equals: (answer at: 1) size.
		self assert: 1 equals: (answer at: 2) size.
		self assert: { true. false. true } equals: { self extensionIn: core has: 'toolEarly'. self extensionIn: shop has: 'toolEarly'. self extensionIn: shop has: 'toolPlain' } ]
]

{ #category : #tests }
SourcesWriterTest >> testWhatGoesWithASaveStaysOwedWhereAFileIsNotWritten [
	"One of the two files can't be written, or somebody has edited it: as with every move the method is in a file at any moment, what is missing is owed and named, and a later save writes it."
	self withShopCore: [ :shop :core :save | | var answer |
		files refuse: '/sources/', core, '/ToolSessionEditFixture.extension.st'.
		answer := save value: 'toolLate' value: '*', core, '-x'.
		self assert: { true. false } equals: { self extensionIn: shop has: 'toolEarly'. self extensionIn: core has: 'toolEarly' }.
		self assert: #('ToolSessionEditFixture >> toolEarly' 'ToolSessionEditFixture >> toolLate') asArray equals: writer owedTargets asArray sorted.
		self deny: ((answer at: 2) anySatisfy: [ :each | each includesSubstring: 'went with this save' ]).
		files accept: '/sources/', core, '/ToolSessionEditFixture.extension.st'.
		answer := save value: 'toolPlain' value: '*', shop, '-y'.
		self assert: { true. true. false. true } equals: { self extensionIn: core has: 'toolEarly'. self extensionIn: core has: 'toolLate'. self extensionIn: shop has: 'toolEarly'. self extensionIn: shop has: 'toolPlain' }.
		self assert: #() asArray equals: writer owedTargets asArray ].
	self withShopCore: [ :shop :core :save | | var answer path edited entry |
		path := '/sources/', shop, '/ToolSessionEditFixture.extension.st'.
		files takeBases.
		edited := (files textAt: path) copyReplaceAll: '^ #toolPlain' with: '^ #byHand'.
		files at: path put: edited.
		"Nothing of Shop-Core is written: with its package.st no build would take Shop's folder as it is."
		answer := save value: 'toolLate' value: '*', core, '-x'.
		self assert: edited equals: (files textAt: path).
		self assert: #() asArray equals: (answer at: 1) asArray.
		self assert: ((answer at: 2) anySatisfy: [ :each | each beginsWith: shop, '/ToolSessionEditFixture.extension.st was not written: it changed on disk' ]).
		self assert: nil equals: (files textAt: '/sources/', core, '/package.st').
		self assert: #('ToolSessionEditFixture >> toolEarly' 'ToolSessionEditFixture >> toolLate') asArray equals: writer owedTargets asArray sorted.
		"Once the edit is taken in, the next save writes all of it."
		entry := writer poll at: 1.
		self install: 'toolPlain
	^ #byHand' in: ToolSessionEditFixture classified: ('*', shop, '-x') asSymbol.
		self assert: #adopted equals: ((writer adopted: (entry at: 1) hash: (entry at: 2) keep: #()) at: 1).
		save value: 'toolPlain' value: '*', shop, '-y'.
		self assert: #() asArray equals: writer owedTargets asArray.
		self assert: { true. true. false. true } equals: { self extensionIn: core has: 'toolEarly'. self extensionIn: core has: 'toolLate'. self extensionIn: shop has: 'toolEarly'. self extensionIn: shop has: 'toolPlain' } ]
]

{ #category : #'tests - disk changes' }
SourcesWriterTest >> testLineEndsAreFormButInStrings [
	"Both ways, in a method with comments, quotes in them, strings and characters: each line end is another one but those in a string and a line feed that is a character. Two sources that differ in line ends alone say the same, unless it is in a string."
	| lf crlf with |
	lf := Character lf asString.
	crlf := String with: Character cr with: Character lf.
	with := [ :text :outside :inside | (text copyReplaceAll: '%' with: outside) copyReplaceAll: '~' with: inside ].
	#('a%	"it''s%two: $"%	^ #(''ä~''''~'' $'' $" #''b~'') %' '%%"%"' '''~' 'ü' '') do: [ :text | | unix windows |
		unix := with value: text value: lf value: lf.
		windows := with value: text value: crlf value: lf.
		self assert: windows equals: (writer text: unix withLineEnds: crlf).
		self assert: unix equals: (writer text: windows withLineEnds: lf).
		self assert: windows equals: (writer text: windows withLineEnds: crlf).
		self assert: (writer source: unix saysTheSameAs: windows).
		(text includes: $~) ifTrue: [ self deny: (writer source: unix saysTheSameAs: (with value: text value: lf value: crlf)) ] ].
	self assert: '$', lf, crlf equals: (writer text: '$', lf, lf withLineEnds: crlf).
	self assert: '$', crlf equals: (writer text: '$', crlf withLineEnds: lf)
]
