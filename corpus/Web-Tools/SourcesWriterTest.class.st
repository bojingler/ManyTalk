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
	self assert: #(#instance #class #instance) equals: (chunks collect: [ :each | each at: 4 ]).
	self assert: #(#at:put: #+ #unary) equals: (chunks collect: [ :each | each at: 5 ]).
	self assert: #(93 93 93) equals: (chunks collect: [ :each | bytes at: (each at: 3) ]).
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
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') equals: (answer at: 1).
	self assert: #() equals: (answer at: 2).
	self assert: answer isReadOnly.
	self assert: (files textAt: self classFile) equals: original, (String with: Character lf), (self rendering: #toolWriterProbe).
	self install: 'toolWriterProbe
	^ #changed' in: ToolSessionEditFixture classified: #checks.
	writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: (files textAt: self classFile) equals: original, (String with: Character lf), (self rendering: #toolWriterProbe).
	self assert: ((files textAt: self classFile) includesSubstring: '^ #changed').
	answer := writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: #() equals: (answer at: 1).
	self assert: 2 equals: files writes size.
	self removeSelector: #toolWriterProbe.
	writer syncMethod: #toolWriterProbe side: #instance className: 'ToolSessionEditFixture' categories: #().
	self assert: (files textAt: self classFile) equals: original ]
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
	self assert: #('Web-Server/ToolSessionEditFixture.extension.st') equals: (answer at: 1).
	self assert: (files textAt: self classFile) equals: self fixtureFile.
	self assert: (files textAt: extensionFile) equals: ((ToolSession on: nil) tonelOfExtensionsOf: ToolSessionEditFixture inPackage: 'Web-Server').
	before := (ToolSession on: nil) extensionCategoriesOf: ToolSessionEditFixture.
	self assert: (before includes: '*Web-Server').
	self install: 'toolWriterMoved
	^ #moved' in: ToolSessionEditFixture classified: #checks.
	answer := writer syncMethod: #toolWriterMoved side: #instance className: 'ToolSessionEditFixture' categories: before.
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st' 'Web-Server/ToolSessionEditFixture.extension.st') equals: (answer at: 1).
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
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') equals: (answer at: 1).
	self assert: (files textAt: self classFile) equals: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	answer := writer syncMethod: #neverDefinedHere side: #instance className: 'ToolSessionValueFixture' categories: #().
	self assert: #() equals: (answer at: 1).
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
	self assert: #(#variable #describeForExport) equals: (writer headerExtrasOfClassNamed: 'ToolSessionEditFixture') asArray.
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
	self assert: #() equals: (answer at: 1).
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
	self assert: #('Web-Tools/package.st') equals: (answer at: 1).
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
