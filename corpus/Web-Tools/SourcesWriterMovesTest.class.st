"The ways in which a class's file can go to the folder of another package, as by git mv, and be taken in, and what has to hold after a later save: the class is in the package of the folder that its file is in, and every method is in one file. A row is as in the table of ways in which a method's file can change: { the way. packages there are
beside WayBase and WayShop. methods there are, { method. category. file }. steps. where each method is then. words that were said, or nil }; a file is WayShop.class or WayShop.extension, of the method's class. The steps take files in through a session of the tools, as the browser and the MCP server do."
Class {
	#name : #SourcesWriterMovesTest,
	#superclass : #TestCase,
	#instVars : [ 'files', 'writer', 'said' ],
	#category : 'Web-Tools'
}

{ #category : #ways }
SourcesWriterMovesTest class >> waysOfMovedClasses [
	^ #(
		('a class moved to another package''s folder, and another method saved' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((moveClass:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) nil)
		('the same, the new file taken in first' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((moveClass:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class') 'WayOrder') (load:of: ('WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) nil)
		('the same, the old one first' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((moveClass:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayShop.class') 'WayOrder') (load:of: ('WayMore.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) nil)
		('the same, there and back' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((moveClass:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (moveClass:from:to: 'WayOrder' 'WayMore' 'WayShop') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.class')) nil)
		('the same, with a method in a third package''s file' ('WayMore' 'WayThird')
			(('WayOrder>>a' 'x' 'WayShop.class') ('WayOrder>>b' '*WayThird-x' 'WayThird.extension'))
			((moveClass:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>a' '*WayThird-x') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayThird.extension') ('WayOrder>>b' 'WayMore.class')) nil)
		('the same, and the class''s header saved' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((moveClass:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (saveClass: 'WayOrder'))
			(('WayOrder>>a' 'WayMore.class')) nil)
		('moved to the folder of a package that the image doesn''t know' ()
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((newFolder: 'WayNew') (moveClass:from:to: 'WayOrder' 'WayShop' 'WayNew') (load:of: ('WayNew.class' 'WayShop.class') 'WayOrder'))
			(('WayOrder>>a' 'WayNew.class')) 'WayNew')
		('its file moved as it is, without a change of the category' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((moveFileOf:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) nil)
		('the same, with a #package of the old folder' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((header:of:in: '#package : ''WayShop''' 'WayOrder' 'WayShop') (load:of: ('WayShop.class') 'WayOrder') (moveFileOf:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x') (says:of:in: '#package : ''WayMore''' 'WayOrder' 'WayMore'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) 'the folder counts')
		('another package written into a file that stays' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((header:of:in: '#package : ''WayMore''' 'WayOrder' 'WayShop') (load:of: ('WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x') (says:of:in: '#package : ''WayShop''' 'WayOrder' 'WayShop'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.class')) 'the folder counts')
		('copied, and the old file deleted only later' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((copyFileOf:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class') 'WayOrder') (is:inPackage: 'WayOrder' 'WayShop') (deleteFileOf:in: 'WayOrder' 'WayShop') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) 'until one of them is deleted')
		('copied and changed, and the copy deleted: nothing of it has come in' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((copyFileOf:from:to: 'WayOrder' 'WayShop' 'WayMore') (put:in:into: 'WayOrder>>c' 'x' 'WayMore.class') (put:in:into: 'WayOrder>>d' '*WayMore' 'WayMore.extension')
				(load:of: ('WayMore.class' 'WayMore.extension') 'WayOrder') (lacks: 'WayOrder>>c') (lacks: 'WayOrder>>d') (deleteFileOf:in: 'WayOrder' 'WayMore') (load:of: ('WayMore.extension') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.class') ('WayOrder>>d' 'WayMore.extension')) 'until one of them is deleted')
		('copied and changed, and the old one deleted: all of the copy comes in' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class') ('WayOrder>>e' 'x' 'WayShop.class'))
			((copyFileOf:from:to: 'WayOrder' 'WayShop' 'WayMore') (put:in:into: 'WayOrder>>c' 'x' 'WayMore.class')
				(load:of: ('WayMore.class') 'WayOrder') (lacks: 'WayOrder>>c') (deleteFileOf:in: 'WayOrder' 'WayShop') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class') ('WayOrder>>c' 'WayMore.class') ('WayOrder>>e' 'WayMore.class')) 'until one of them is deleted')
		('its file with other line ends: nobody is asked, and a save keeps them' ()
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((lineEndsOf:in: 'WayOrder' 'WayShop') (save:in: 'WayOrder>>b' 'x') (hasOwnLineEnds:in: 'WayOrder' 'WayShop') (otherFormOf:in: 'WayOrder' 'WayShop') (evaluated:in: 'WayOrder>>a' 'y') (differsNot) (save:in: 'WayOrder>>a' 'z') (saveClass: 'WayOrder') (hasOwnLineEnds:in: 'WayOrder' 'WayShop') (differsNot))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.class')) nil)
		('moved, with other line ends' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((lineEndsOf:in: 'WayOrder' 'WayShop') (moveFileOf:from:to: 'WayOrder' 'WayShop' 'WayMore') (load:of: ('WayMore.class' 'WayShop.class') 'WayOrder') (save:in: 'WayOrder>>b' 'x') (hasOwnLineEnds:in: 'WayOrder' 'WayMore') (differsNot))
			(('WayOrder>>a' 'WayMore.class') ('WayOrder>>b' 'WayMore.class')) nil))
]

{ #category : #running }
SourcesWriterMovesTest >> setUp [
	said := OrderedCollection new.
	files := RecordingFiles new.
	writer := SourcesWriterBeside on: '/sources' files: files
]

{ #category : #running }
SourcesWriterMovesTest >> tearDown [
	| names |
	files := nil.
	names := PackageManager packageNames select: [ :each | each asString asLowercase beginsWith: 'way' ].
	#(WayItem WayOrder WayORDER) do: [ :each | (Smalltalk includesKey: each) ifTrue: [ PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ] ].
	2 timesRepeat: [ (names asArray sorted: [ :a :b | a asString > b asString ]) do: [ :each | PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ] ].
	SystemChangeNotifier flush
]

{ #category : #running }
SourcesWriterMovesTest >> begin: morePackages with: someMethods [
	"The world of a way: its packages, classes and methods in the image, each in its file, which the host has read."
	#('WayBase' 'WayShop') , morePackages do: [ :each | self evaluatedDefine: each. writer syncPackage: each ].
	self evaluatedMake: 'WayItem' in: 'WayBase'.
	self evaluatedMake: 'WayOrder' in: 'WayShop'.
	#('WayItem' 'WayOrder') do: [ :each | writer syncClass: each categories: #() ].
	someMethods do: [ :each |
		self evaluated: (each at: 1) in: (each at: 2).
		self put: (each at: 1) in: (each at: 2) into: (each at: 3) ].
	files takeBases.
	said := OrderedCollection new
]

{ #category : #support }
SourcesWriterMovesTest >> tryEach: someWays [
	someWays do: [ :row |
		[ self setUp.
		self begin: (row at: 2) with: (row at: 3).
		(row at: 4) do: [ :step | self perform: step first withArguments: (step copyFrom: 2 to: step size) ].
		(row at: 5) do: [ :each |
			self assert: { row at: 1. each first. (each copyFrom: 2 to: each size) asArray } equals: { row at: 1. each first. self filesWith: each first } ].
		self assert: { row at: 1. ((row at: 5) select: [ :each | each size > 1 ]) size } equals: { row at: 1. self keysInFiles size }.
		(row at: 6) isNil
			ifTrue: [ self assert: { row at: 1. #() asArray } equals: { row at: 1. self saidAboutMoves } ]
			ifFalse: [ self assert: (said anySatisfy: [ :each | each includesSubstring: (row at: 6) ]) description: (row at: 1), ': ', said asArray printString ] ]
				ensure: [ self tearDown ] ].
	self setUp
]

{ #category : #tests }
SourcesWriterMovesTest >> testWaysOfMovedClasses [
	self tryEach: self class waysOfMovedClasses
]

{ #category : #tests }
SourcesWriterMovesTest >> testNothingIsTakenInWhereTheWriterDoesNotSayWhatMoved [
	"Whether a class's file went to another folder or is gone the writer alone can say. Where it fails, the load fails and says why, and the class stays as it is. It was taken for one that goes, and was removed."
	| var reply |
	self begin: #('WayMore') with: #(('WayOrder>>a' 'x' 'WayShop.class')).
	self moveClass: 'WayOrder' from: 'WayShop' to: 'WayMore'.
	writer silent: #(#classFilesOf:).
	#(('WayShop.class') ('WayMore.class' 'WayShop.class')) do: [ :each |
		reply := self answerToLoad: each of: 'WayOrder'.
		self assert: (((reply at: 'error') at: 'text') includesSubstring: 'out of order') description: reply printString.
		self assert: (self methodOf: 'WayOrder>>a') notNil.
		self assert: #WayShop equals: (Behavior packageOf: (Smalltalk at: #WayOrder)) ].
	"Failing at the end, when the image has the files: they still count as different, and the next load settles them."
	writer silent: #(#adoptedFiles:).
	reply := (self answerToLoad: #('WayMore.class' 'WayShop.class') of: 'WayOrder') at: 'result'.
	self assert: ((reply at: 'files') allSatisfy: [ :each | (each at: 'state') = 'remaining' ]).
	self assert: ((reply at: 'warnings') anySatisfy: [ :each | each includesSubstring: 'out of order' ]).
	writer silent: #().
	self load: #('WayMore.class' 'WayShop.class') of: 'WayOrder'.
	writer poll.
	self assert: writer divergedFiles isEmpty.
	self assert: (self methodOf: 'WayOrder>>a') notNil.
	self assert: #WayMore equals: (Behavior packageOf: (Smalltalk at: #WayOrder))
]

{ #category : #steps }
SourcesWriterMovesTest >> moveClass: aName from: aPackageName to: anotherName [
	"By hand: the file in the other folder, with the category of its package, as a build asks for it."
	| old |
	old := '/sources/', aPackageName, '/', aName, '.class.st'.
	files at: '/sources/', anotherName, '/', aName, '.class.st' put: ((files textAt: old) copyReplaceAll: '#category : ''', aPackageName with: '#category : ''', anotherName).
	files remove: old
]

{ #category : #steps }
SourcesWriterMovesTest >> moveFileOf: aName from: aPackageName to: anotherName [
	"As git mv does it: nothing in the file is another."
	self copyFileOf: aName from: aPackageName to: anotherName.
	self deleteFileOf: aName in: aPackageName
]

{ #category : #steps }
SourcesWriterMovesTest >> copyFileOf: aName from: aPackageName to: anotherName [
	files at: '/sources/', anotherName, '/', aName, '.class.st' put: (files textAt: '/sources/', aPackageName, '/', aName, '.class.st')
]

{ #category : #steps }
SourcesWriterMovesTest >> deleteFileOf: aName in: aPackageName [
	files remove: '/sources/', aPackageName, '/', aName, '.class.st'
]

{ #category : #steps }
SourcesWriterMovesTest >> header: aPair of: aName in: aPackageName [
	"By hand: one pair more in the header."
	| path |
	path := '/sources/', aPackageName, '/', aName, '.class.st'.
	files at: path put: ((files textAt: path) copyReplaceAll: '#superclass' with: aPair, ', #superclass')
]

{ #category : #steps }
SourcesWriterMovesTest >> says: aPair of: aName in: aPackageName [
	self assert: ((files textAt: '/sources/', aPackageName, '/', aName, '.class.st') includesSubstring: aPair) description: aPair
]

{ #category : #steps }
SourcesWriterMovesTest >> is: aName inPackage: aPackageName [
	self assert: aPackageName equals: (Behavior packageOf: (Smalltalk at: aName asSymbol)) asString
]

{ #category : #steps }
SourcesWriterMovesTest >> lineEndsOf: aName in: aPackageName [
	"As a checkout on Windows leaves the file."
	| path |
	path := '/sources/', aPackageName, '/', aName, '.class.st'.
	files at: path put: ((files textAt: path) copyReplaceAll: (String with: Character lf) with: (String with: Character cr with: Character lf))
]

{ #category : #steps }
SourcesWriterMovesTest >> hasOwnLineEnds: aName in: aPackageName [
	"Every line end is CRLF still."
	| text crlf |
	text := files textAt: '/sources/', aPackageName, '/', aName, '.class.st'.
	crlf := String with: Character cr with: Character lf.
	self assert: (text includesSubstring: crlf) description: text.
	self deny: ((text copyReplaceAll: crlf with: '') includes: Character lf) description: text printString
]

{ #category : #steps }
SourcesWriterMovesTest >> differsNot [
	writer poll.
	self assert: writer divergedFiles isEmpty description: writer divergedFiles printString
]

{ #category : #steps }
SourcesWriterMovesTest >> otherFormOf: aName in: aPackageName [
	"By hand: the keys of the header in another order, and the categories in quotes."
	| path text |
	path := '/sources/', aPackageName, '/', aName, '.class.st'.
	text := files textAt: path.
	self assert: (text includesSubstring: '#name : #', aName, ',') description: text.
	files at: path put: (((text copyReplaceAll: '#name : #', aName, ',' with: '') copyReplaceAll: '#superclass : #IdentityObject' with: '#superclass : #IdentityObject, ''name'' : ''', aName, '''')
		copyReplaceAll: '#category : #x }' with: '''category'':''x''}')
]

{ #category : #tests }
SourcesWriterMovesTest >> testOfAFileThatNoBuildTakesNothingIsLoaded [
	"The words of the build with the line, and that the rest of the file waits: for a load, and for a save. Nothing of the file comes in, nor is it taken note of where all that it says is in the image; once it is mended, all of it does."
	| path reply words refusal |
	words := 'WayShop/WayOrder.class.st:12:4: WayOrder >> a is defined twice in this file'.
	path := 'WayShop/WayOrder.class.st'.
	self begin: #() with: #(('WayOrder>>a' 'x' 'WayShop.class')).
	self put: 'WayOrder>>c' in: 'x' into: 'WayShop.class'.
	files refuseIn: path saying: words.
	reply := (self answerToLoad: #('WayShop.class') of: 'WayOrder') at: 'result'.
	self assert: #('file WayShop/WayOrder.class.st') asArray equals: ((reply at: 'refused') collect: [ :each | each at: 'target' ]) asArray.
	self assert: ((((reply at: 'refused') at: 1) at: 'text') includesSubstring: words, '. Mend that').
	self assert: ((((reply at: 'refused') at: 1) at: 'text') includesSubstring: 'the rest of the file waits').
	self assert: (self methodOf: 'WayOrder>>c') isNil.
	refusal := writer refusalForTargets: { { #class. 'WayOrder' } asReadOnlyCopy } asReadOnlyCopy.
	self assert: ((refusal at: 3) includesSubstring: 'no build takes it: ', words) description: (refusal at: 3).
	self change: (MethodSave className: #WayOrder side: #instance source: (self sourceOf: 'WayOrder>>c') category: #x epoch: nil).
	writer poll.
	self assert: 1 equals: writer divergedFiles size.
	files refuseIn: path saying: nil.
	self lineEndsOf: 'WayOrder' in: 'WayShop'.
	self differsNot
]

{ #category : #steps }
SourcesWriterMovesTest >> lacks: aMethod [
	self assert: (self methodOf: aMethod) isNil description: aMethod
]

{ #category : #steps }
SourcesWriterMovesTest >> newFolder: aPackageName [
	files at: '/sources/', aPackageName, '/package.st' put: 'Package { #name : #', aPackageName, ', #requires : [ #WayBase ] }'
]

{ #category : #steps }
SourcesWriterMovesTest >> load: someFiles of: aClassName [
	"Take someFiles in, as adopt_changes and Load from disk do; what stays out is said."
	| reply |
	reply := (self answerToLoad: someFiles of: aClassName) at: 'result'.
	(reply at: 'refused') do: [ :each | said add: (each at: 'text') ].
	said addAll: (reply at: 'warnings')
]

{ #category : #steps }
SourcesWriterMovesTest >> answerToLoad: someFiles of: aClassName [
	| connection session |
	connection := RecordingConnection new.
	session := ToolSession on: connection.
	session sourcesWriter: writer.
	writer poll.
	connection queue: (Json render: (Dictionary new
		at: 'id' put: 1;
		at: 'op' put: 'code.loadFromDisk';
		at: 'args' put: (Dictionary new at: 'files' put: (someFiles collect: [ :each | | path |
			path := self pathOf: each of: aClassName.
			Dictionary new at: 'path' put: path; at: 'hash' put: ((writer divergedFiles detect: [ :one | (one at: 1) = path ] ifNone: [ { path. nil } ]) at: 2); yourself ]) asArray; yourself);
		yourself)).
	session step.
	^ connection sentObjects last
]

{ #category : #steps }
SourcesWriterMovesTest >> save: aMethod in: aCategory [
	| method before |
	method := self methodOf: aMethod.
	before := method isNil ifTrue: [ #() ] ifFalse: [ { method category } ].
	(self evaluated: aMethod in: aCategory) ifFalse: [ ^ self ].
	self note: (writer syncMethod: (self selectorOf: aMethod) side: (self sideOf: aMethod) className: (self classNameOf: aMethod) categories: before)
]

{ #category : #steps }
SourcesWriterMovesTest >> evaluated: aMethod in: aCategory [
	"An evaluation, or a program, changes the image and no file."
	^ self change: (MethodSave className: (self classNameOf: aMethod) asSymbol side: (self sideOf: aMethod) source: (self sourceOf: aMethod) category: aCategory asSymbol epoch: nil)
]

{ #category : #steps }
SourcesWriterMovesTest >> evaluatedDefine: aPackageName [
	PackageManager apply: (PackageDefinition name: aPackageName asSymbol requires: (aPackageName = 'WayBase' ifTrue: [ #(#'Kernel-Objects') ] ifFalse: [ #(#WayBase) ]) comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ]
]

{ #category : #steps }
SourcesWriterMovesTest >> saveClass: aName [
	self note: (writer syncClass: aName categories: #())
]

{ #category : #steps }
SourcesWriterMovesTest >> evaluatedMake: aName in: aPackageName [
	PackageManager apply: (ClassSave package: aPackageName asSymbol definition: 'Class { #name : #', aName, ', #superclass : #IdentityObject, #category : ''', aPackageName, ''' }' comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ]
]

{ #category : #support }
SourcesWriterMovesTest >> change: aCodeChange [
	"Whether the change was made. A star that names no package is refused, and so is the removal of a package that has methods on another one's classes: the steps at random try both."
	^ (PackageManager apply: aCodeChange ifRefused: [ :refusal | refusal ]) isRefusal not
]

{ #category : #support }
SourcesWriterMovesTest >> put: aMethod in: aCategory into: aFile [
	"The method at the end of aFile, as it stands in a repository."
	| path text |
	path := '/sources/', (self pathOf: aFile of: (self classNameOf: aMethod)).
	text := (files textAt: path) ifNil: [ 'Extension { #name : #', (self classNameOf: aMethod), ' }
' ].
	files at: path put: text, '
{ #category : #''', aCategory, ''' }
', (aMethod copyReplaceAll: '>>' with: ' >> '), ' [
	^ 1
]
'
]

{ #category : #support }
SourcesWriterMovesTest >> note: anAnswer [
	said addAll: (anAnswer at: 2)
]

{ #category : #support }
SourcesWriterMovesTest >> saidAboutMoves [
	"What was said, where a row expects nothing: all but that an edit was refused earlier."
	^ (said reject: [ :each | (each includesSubstring: ' was not written') or: [ (each includesSubstring: ' stays in ') or: [ each includesSubstring: 'is in no file' ] ] ]) asArray
]

{ #category : #support }
SourcesWriterMovesTest >> pathOf: aFile of: aClassName [
	"'WayShop.class' of 'WayOrder' is WayShop/WayOrder.class.st."
	| dot |
	dot := aFile indexOf: $..
	^ (aFile copyFrom: 1 to: dot - 1), '/', aClassName, (aFile copyFrom: dot to: aFile size), '.st'
]

{ #category : #support }
SourcesWriterMovesTest >> keysInFiles [
	"'WayOrder>>a' -> the files that have it, 'WayShop.class', of every file that a build reads."
	| found |
	found := Dictionary new.
	files paths do: [ :path | | parts name dot var split |
		parts := (path copyFrom: '/sources/' size + 1 to: path size).
		name := parts copyFrom: (parts indexOf: $/) + 1 to: parts size.
		dot := name indexOf: $..
		(name ~= 'package.st' and: [ (files textAt: '/sources/', (parts copyFrom: 1 to: (parts indexOf: $/)), 'package.st') notNil ]) ifTrue: [
			split := writer chunksOf: (files read: path).
			(split at: 2) do: [ :chunk |
				(found at: (name copyFrom: 1 to: dot - 1), ((chunk at: 4) == #class ifTrue: [ ' class>>' ] ifFalse: [ '>>' ]), (chunk at: 5) ifAbsentPut: [ OrderedCollection new ])
					add: (parts copyFrom: 1 to: (parts indexOf: $/) - 1), (name copyFrom: dot to: name size - 3) ] ] ].
	^ found
]

{ #category : #support }
SourcesWriterMovesTest >> filesWith: aMethod [
	^ (self keysInFiles at: aMethod ifAbsent: [ #() ]) asArray sorted
]

{ #category : #support }
SourcesWriterMovesTest >> classNameOf: aMethod [
	^ aMethod copyFrom: 1 to: (aMethod indexOf: ((aMethod includes: Character space) ifTrue: [ Character space ] ifFalse: [ $> ])) - 1
]

{ #category : #support }
SourcesWriterMovesTest >> sideOf: aMethod [
	^ (aMethod includes: Character space) ifTrue: [ #class ] ifFalse: [ #instance ]
]

{ #category : #support }
SourcesWriterMovesTest >> selectorOf: aMethod [
	^ (aMethod copyFrom: (aMethod indexOf: $>) + 2 to: aMethod size) asSymbol
]

{ #category : #support }
SourcesWriterMovesTest >> behaviorOf: aMethod [
	| class |
	class := Smalltalk at: (self classNameOf: aMethod) asSymbol.
	^ (self sideOf: aMethod) == #class ifTrue: [ Behavior classOf: class ] ifFalse: [ class ]
]

{ #category : #support }
SourcesWriterMovesTest >> methodOf: aMethod [
	^ Behavior methodOf: (self behaviorOf: aMethod) at: (self selectorOf: aMethod)
]

{ #category : #support }
SourcesWriterMovesTest >> sourceOf: aMethod [
	^ (self selectorOf: aMethod) asString, '
	^ 1'
]
