"Which package a method belongs to: the one that its category names, *Package or *Package-protocol, and the class's for a category without a star. Package class decides what a category names, for the registry of dependents, PackageManager, the tool sessions and the sources' writer, by the image builder's rule; the tables here are those of mt-syntax's a_category_names_the_longest_package_there_is and mt-boot's a_category_that_names_another_package_is_refused_with_the_one_to_write, word for word. PackageManager refuses a star that no file would hold."
Class {
	#name : #PackageCategoryTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #running }
PackageCategoryTest >> tearDown [
	#(#categoryProbe) do: [ :each |
		(SystemChangeFixture includesSelector: each) ifTrue: [ SystemChangeFixture privateRemoveSelector: each ] ].
	SystemChangeNotifier flush
]

{ #category : #tests }
PackageCategoryTest >> testACategoryNamesTheLongestPackageThereIs [
	| packages |
	packages := #('Shop' 'Shop-Core' 'Shop-Core-Tests' 'Kernel-Objects').
	#(#('*Shop' #Shop) #('*Shop-accessing' #Shop) #('*Shop-Core' #'Shop-Core') #('*Shop-Core-accessing' #'Shop-Core')
		#('*Shop-Core-Tests-a-b' #'Shop-Core-Tests') #('*Shop-Cores' #Shop) #('*Shop-' #Shop) #('*Shops' nil) #('*shop-core' nil)
		#('*Nowhere-Shop' nil) #('*' nil) #('' nil) #('accessing' nil) #('Shop-Core' nil))
		do: [ :row | self assert: (row at: 2) equals: (Package nameInCategory: (row at: 1) known: [ :name | packages includes: name ]) ].
	self assert: nil equals: (Package nameInCategory: nil known: [ :name | true ]).
	self assert: #Shop equals: (Package nameInCategory: #'*Shop-accessing' known: [ :name | packages includes: name ])
]

{ #category : #fixture }
PackageCategoryTest >> problemOf: aCategoryOrNil method: aMethodName in: aPackageName onClassOf: anOwnerName [
	^ Package
		problemOfCategory: aCategoryOrNil
		ofMethod: aMethodName
		in: aPackageName
		onClassOf: anOwnerName
		known: [ :name | #('Shop' 'Shop-Core' 'Kernel-Objects') includes: name ]
]

{ #category : #tests }
PackageCategoryTest >> testTheProblemSaysWhatTheCategoryNamesAndWhatToWrite [
	#(#('*Nowhere-adding' 'Order >> a' 'Shop' 'Shop' 'Order >> a: Order is a class of Shop itself, and `*Nowhere-adding` names no package (capitals count). Write a protocol without a star')
		#('*Shop-Core' 'Order class >> b' 'Shop' 'Shop' 'Order class >> b: Order is a class of Shop itself, and `*Shop-Core` names Shop-Core, the longest name of a package that is there. Write a protocol without a star')
		#('*Shop-Core---asking' 'Object >> c' 'Shop' 'Kernel-Objects' 'Object >> c: Shop adds this method to a class of Kernel-Objects, so its category has to name Shop, and `*Shop-Core---asking` names Shop-Core, the longest name of a package that is there. Write { #category : #''*Shop-asking'' }, or move the method into the folder of Shop-Core if it is that one''s')
		#('Core-asking' 'Object >> d' 'Shop' 'Kernel-Objects' 'Object >> d: Shop adds this method to a class of Kernel-Objects, so its category has to name Shop, and `Core-asking` names none. Write { #category : #''*Shop'' }')
		#('*Kernel-Objects-shop' 'Object >> f' 'Shop-Core' 'Kernel-Objects' 'Object >> f: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*Kernel-Objects-shop` names Kernel-Objects. Write { #category : #''*Shop-Core-shop'' }')
		#('accessing' 'Object class >> g' 'Shop-Core' 'Kernel-Objects' 'Object class >> g: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `accessing` names none. Write { #category : #''*Shop-Core-accessing'' }')
		#('*shop-core-asking' 'Object >> h' 'Shop-Core' 'Kernel-Objects' 'Object >> h: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*shop-core-asking` names no package (capitals count). Write { #category : #''*Shop-Core-asking'' }')
		#(nil 'Object >> i' 'Shop-Core' 'Kernel-Objects' 'Object >> i: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and it has none. Write { #category : #''*Shop-Core'' }')
		#('*Nowhere' 'Object >> j' 'Shop-Core' 'Kernel-Objects' 'Object >> j: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*Nowhere` names no package (capitals count). Write { #category : #''*Shop-Core'' }'))
		do: [ :row | self assert: (row at: 5) equals: (self problemOf: (row at: 1) method: (row at: 2) in: (row at: 3) onClassOf: (row at: 4)) ].
	#(#('adding' 'Shop' 'Shop') #('*Shop-adding' 'Shop' 'Shop') #(nil 'Shop' 'Shop') #('*Shop-more' 'Shop' 'Kernel-Objects') #('*Shop-Core' 'Shop-Core' 'Kernel-Objects') #('*Shop-Core-a-b' 'Shop-Core' 'Shop'))
		do: [ :row | self assert: nil equals: (self problemOf: (row at: 1) method: 'Order >> k' in: (row at: 2) onClassOf: (row at: 3)) ]
]

{ #category : #tests }
PackageCategoryTest >> testAStarThatNoFileWouldHoldIsRefused [
	"The browser's and the tools' way in, PackageManager. SystemChangeFixture is of Kernel-Tests."
	| save refusal |
	save := [ :category | PackageManager apply: (MethodSave behavior: SystemChangeFixture source: 'categoryProbe ^ 1' category: category epoch: nil) ifRefused: [ :each | each ] ].
	refusal := save value: '*kernel-actors-probe'.
	self assert: refusal isRefusal.
	self assert: #refused equals: refusal tag.
	self assert: (refusal text beginsWith: '`*kernel-actors-probe` names no package that the image has (capitals count), and the method would get into no file: write `*Kernel-Actors-probe`').
	self assert: ((save value: '*Nowhere') text endsWith: 'and the method would get into no file: write a star and the name of the package that adds the method, which has to be defined first').
	self deny: (SystemChangeFixture includesSelector: #categoryProbe).
	#('*Kernel-Actors-probe' '*Kernel-Actors' '*Kernel-Tests-probe' 'probes') do: [ :each |
		self deny: (save value: each) isRefusal.
		self assert: each equals: (SystemChangeFixture compiledMethodAt: #categoryProbe) category asString ]
]

{ #category : #support }
PackageCategoryTest >> withPackage: aBlock [
	"aBlock with the name of a package of its own and of a class Sub below Base in it, { package. base. sub }; all of it is gone afterwards, and what aBlock defined as the package's -Core with it."
	| number package base sub |
	number := (Array new: 1) identityHash printString.
	package := ('CategoryTest', number) asSymbol.
	base := ('CategoryBase', number) asSymbol.
	sub := ('CategorySub', number) asSymbol.
	[ PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of PackageCategoryTest.').
	PackageManager apply: (ClassSave package: package definition: (self headerOf: base under: #IdentityObject variables: '''size''' in: package) comment: nil).
	PackageManager apply: (ClassSave package: package definition: (self headerOf: sub under: base variables: '' in: package) comment: nil).
	aBlock value: package value: base value: sub ]
		ensure: [
			{ sub. base } do: [ :each | PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ].
			#(#categoryProbe #categoryOther) do: [ :each | (SystemChangeFixture includesSelector: each) ifTrue: [ PackageManager apply: (MethodRemoval behavior: SystemChangeFixture selector: each) ] ].
			{ (package, '-Core') asSymbol. package } do: [ :each | PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #support }
PackageCategoryTest >> headerOf: aName under: aSuperclassName variables: aString in: aPackageName [
	^ 'Class { #name : #', aName, ', #superclass : #', aSuperclassName, ', #instVars : [ ', aString, ' ], #category : ''', aPackageName, ''' }'
]

{ #category : #support }
PackageCategoryTest >> refusalOf: aCodeChange [
	"The refusal of aCodeChange through the tools, which has to be one."
	| answer |
	answer := PackageManager apply: aCodeChange origin: nil filesFollow: false ifRefused: [ :each | each ].
	self assert: answer isRefusal.
	self assert: #refused equals: answer tag.
	^ answer text
]

{ #category : #tests }
PackageCategoryTest >> testMethodsThatComeWithAClassAreRefusedUnderAStarThatNamesNoPackage [
	"A class's definition, its new version and a change of its variables bring methods. Since 0.1.0 one under such a star came in without a word, got into no file and was gone after a restart."
	self withPackage: [ :package :base :sub |
		| fresh methods var text old |
		fresh := (base, 'Fresh') asSymbol.
		methods := { { #instance. 'lost ^ 1'. #'*Nowhere-x' }. { #instance. 'kept ^ 1'. #accessing }. { #class. 'lostToo ^ 1'. #'*nowhere' } }.
		text := self refusalOf: (ClassSave package: package definition: (self headerOf: fresh under: #IdentityObject variables: '' in: package) comment: nil newVersion: false methods: methods).
		self assert: fresh, '>>lost in `*Nowhere-x`, ', fresh, ' class>>lostToo in `*nowhere`: these categories name no package that the image has (capitals count), and the methods would get into no file: write a protocol without a star for a method of ', package, '''s own, or a star and the name of the package that adds the method, which has to be defined first' equals: text.
		self deny: (Smalltalk includesKey: fresh).
		old := Smalltalk at: sub.
		text := self refusalOf: (ClassSave package: package definition: (self headerOf: sub under: base variables: '''more''' in: package) comment: nil newVersion: true methods: { { #instance. 'lost ^ 1'. #'*Nowhere-x' } }).
		self assert: (text beginsWith: sub, '>>lost in `*Nowhere-x`: the category names no package').
		self assert: old == (Smalltalk at: sub).
		"Of the class itself and of one below it."
		{ { { #instance. 'lost ^ weight'. #'*Nowhere-x' } } -> base. { { #instance. 'lost ^ weight'. #'*Nowhere-x'. sub } } -> sub } do: [ :each |
			text := self refusalOf: (ClassUpdate className: base definition: (self headerOf: base under: #IdentityObject variables: '''size'', ''weight''' in: package) comment: nil methods: each key).
			self assert: (text beginsWith: each value, '>>lost in `*Nowhere-x`: the category names no package').
			self assert: 1 equals: (Smalltalk at: base) instSize ].
		"The star of the class's own package, and of another one that there is, as well as none."
		PackageManager apply: (ClassUpdate className: base definition: (self headerOf: base under: #IdentityObject variables: '''size'', ''weight''' in: package) comment: nil methods: { { #instance. 'own ^ weight'. ('*', package, '-x') asSymbol }. { #instance. 'others ^ weight'. #'*Kernel-Tests' }. { #instance. 'plain ^ weight'. nil } }).
		self assert: 2 equals: (Smalltalk at: base) instSize ]
]

{ #category : #tests }
PackageCategoryTest >> testAPackageThatTakesMethodsIsRefusedForTheToolsAlone [
	"*Shop-Core-x is Shop's as long as there is no Shop-Core, and lies in Shop's folder. With Shop-Core it is that one's, and the next build refuses it in Shop's folder. Who defines Shop-Core in the browser or with Claude is asked to save the method first, since the two can ask. A program is not stopped by it: the answer says which methods go over, and the sources' writer takes them along."
	self withPackage: [ :package :base :sub |
		| core star save defined words |
		core := (package, '-Core') asSymbol.
		star := '*', core, '-x'.
		save := [ :selector :category | PackageManager apply: (MethodSave behavior: SystemChangeFixture source: selector, ' ^ 1' category: category epoch: nil) ].
		save value: 'categoryProbe' value: star.
		save value: 'categoryOther' value: '*', package, '-Corner'.
		self assert: 'a package ', core, ' would take a method from another one, since a category names the longest name of a package that there is. Save first SystemChangeFixture >> categoryProbe under `*', package, '-x` instead of `', star, '`. What belongs to ', core, ' gets its category back once the package is there'
			equals: (self refusalOf: (PackageDefinition name: core)).
		self deny: (PackageManager includesPackage: core).
		save value: 'categoryProbe' value: '*', package, '-x'.
		PackageManager apply: (PackageDefinition name: core).
		save value: 'categoryProbe' value: star.
		"And back: the package is not removed while it has a method on another one's class."
		self assert: 'the package ', core printString, ' has a method on classes of other packages, which would be left without a file: SystemChangeFixture >> categoryProbe in `', star, '`. Remove it first, or save it under another package''s category'
			equals: (self refusalOf: (PackageRemoval name: core)).
		save value: 'categoryProbe' value: '*', package, '-x'.
		PackageManager apply: (PackageRemoval name: core).
		self deny: (PackageManager includesPackage: core).
		"So a package that was just removed has nothing to take, and is defined again."
		self deny: (PackageManager apply: (PackageDefinition name: core) origin: nil filesFollow: false ifRefused: [ :refusal | refusal ]) isRefusal.
		PackageManager apply: (PackageRemoval name: core).
		"A program."
		save value: 'categoryProbe' value: star.
		defined := PackageManager apply: (PackageDefinition name: core).
		words := core, ' takes a method from another package, since a category names the longest name of a package that there is: SystemChangeFixture >> categoryProbe in `', star, '`, which `*', package, '-x` leaves where it is. It stays in its file until a save moves it'.
		self assert: { words } equals: defined warnings asArray.
		self assert: (defined printString endsWith: words).
		save value: 'categoryProbe' value: '*', package, '-x'.
		PackageManager apply: (PackageRemoval name: core) ]
]

{ #category : #tests }
PackageCategoryTest >> testAPackageIsDefinedUnderANameThatItsFolderCanHave [
	"The tools write a package into the folder of its name, and the host takes a few letters alone for that."
	#('Läden' 'Shop X' '-Shop' 'Shop.Core' 'a/b') do: [ :each |
		self deny: (Package isFolderName: each).
		self assert: (self refusalOf: (PackageDefinition name: each)) equals: 'a package can not be called `', each, '`: its folder has its name, and the tools write folders whose names have the letters A to Z and a to z, digits, - and _, and no - in front'.
		self deny: (PackageManager includesPackage: each asSymbol) ].
	#('Shop' 'Shop-Core' 'x_1' '1x' 'Kernel-Objects') do: [ :each | self assert: (Package isFolderName: each) ].
	self deny: (Package isFolderName: '')
]

{ #category : #tests }
PackageCategoryTest >> testAPackageIsJudgedFromTheIndex [
	"Whether a new package would take methods from another one is asked of the index of extension categories, which each save keeps: no walk over the image's methods for each definition, and no answer of yesterday."
	| define save var builds |
	define := [ :name | PackageManager apply: (PackageDefinition name: name requires: #(#'Kernel-Objects') comment: 'A probe.') origin: nil filesFollow: false ifRefused: [ :refusal | refusal ] ].
	save := [ :category | PackageManager apply: (MethodSave className: #SystemChangeFixture side: #instance source: 'categoryProbe ^ 1' category: category epoch: nil) ifRefused: [ :refusal | self fail: refusal text ] ].
	[ self deny: (define value: #'Kernel-Tests-ProbeA') isRefusal.
	builds := PackageManager selectorIndexBuilds.
	save value: #'*Web-Tools-ProbeB-x'.
	self deny: (define value: #'Kernel-Tests-ProbeB') isRefusal.
	self assert: (define value: #'Web-Tools-ProbeB') isRefusal.
	self assert: ((define value: #'Web-Tools-ProbeB') text includesSubstring: 'SystemChangeFixture >> categoryProbe').
	save value: #'*Web-Tools-other'.
	self deny: (define value: #'Web-Tools-ProbeB') isRefusal.
	self assert: builds equals: PackageManager selectorIndexBuilds ]
		ensure: [ #(#'Kernel-Tests-ProbeA' #'Kernel-Tests-ProbeB' #'Web-Tools-ProbeB') do: [ :each | PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #tests }
PackageCategoryTest >> testAProgramMayDefineItsPackageAgain [
	"A script that defines a package at each start went on for as long as that package had no package.st. It gets one with the first class that is saved into it, so the next start has the package, and the script defines it again."
	| define apply tool |
	define := [ :comment | PackageDefinition name: #'Kernel-Tests-ProbeA' requires: #(#'Kernel-Objects') comment: comment ].
	apply := [ :comment | (PackageManager apply: (define value: comment)) kind ].
	tool := [ :comment | PackageManager apply: (define value: comment) origin: nil filesFollow: false ifRefused: [ :refusal | refusal text ] ].
	[ self assert: #packageDefined equals: (apply value: nil).
	self assert: #noChange equals: (apply value: nil).
	self assert: #noChange equals: (apply value: '').
	self should: [ apply value: 'Another.' ] raise: CodeChangeRefused.
	"Whoever defines one with the tools is told."
	self assert: 'the package #''Kernel-Tests-ProbeA'' is already defined' equals: (tool value: nil) ]
		ensure: [ PackageManager apply: (PackageRemoval name: #'Kernel-Tests-ProbeA') ifRefused: [ :refusal | nil ] ]
]

{ #category : #tests }
PackageCategoryTest >> testAProgramMayDefineItsClassAgain [
	"As its package: a class that was saved is there at the next start, and the script that defines it goes on. Who changes the header or a method of it is refused as before, and so is whoever defines it with the tools."
	| name header define refused |
	name := 'PackageCategoryProbe', (Array new: 1) identityHash printString.
	header := [ :variables | 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ', variables, ' ], #category : ''Category-ProbeA'' }' ].
	define := [ :variables :source | PackageManager apply: (ClassSave package: #'Category-ProbeA' definition: (header value: variables) comment: 'A probe.' newVersion: false methods: { { #instance. source. #x } }) ].
	refused := [ :variables :source | [ define value: variables value: source. false ] on: CodeChangeRefused do: [ :error | error return: true ] ].
	[ PackageManager apply: (PackageDefinition name: #'Category-ProbeA' requires: #(#'Kernel-Objects') comment: nil).
	self assert: #classDefined equals: (define value: '''a''' value: 'text ^ ''one  two''') kind.
	PackageManager apply: (MethodSave className: name asSymbol side: #instance source: 'more ^ 1' category: #x epoch: nil).
	self assert: #noChange equals: (define value: '''a''' value: 'text

	^ ''one  two''') kind.
	"An apostrophe in a comment, and the character itself, begin no string."
	PackageManager apply: (MethodSave className: name asSymbol side: #instance source: 'text
	"Don''t ask."

	^ $'' asString , ''one  two''' category: #x epoch: nil).
	self assert: #noChange equals: (define value: '''a''' value: 'text "Don''t ask." ^ $'' asString , ''one  two''') kind.
	self assert: (refused value: '''a''' value: 'text "Do not ask." ^ $'' asString , ''one  two''').
	PackageManager apply: (MethodSave className: name asSymbol side: #instance source: 'text ^ ''one  two''' category: #x epoch: nil).
	self assert: (refused value: '''a'', ''b''' value: 'text ^ ''one  two''').
	self assert: (refused value: '''a''' value: 'text ^ ''one two''').
	self assert: (refused value: '''a''' value: 'other ^ ''one  two''').
	self assert: (PackageManager apply: (ClassSave package: #'Category-ProbeA' definition: (header value: '''a''') comment: 'A probe.') origin: nil filesFollow: false ifRefused: [ :refusal | refusal ]) isRefusal ]
		ensure: [
			PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: #'Category-ProbeA') ifRefused: [ :refusal | nil ] ]
]

{ #category : #tests }
PackageCategoryTest >> testNamesThatDifferInCapitalsAloneAreRefusedForTheTools [
	"On a Mac and on Windows the files of Order and ORDER are one. A program may define both: the sources' writer says it then."
	self withPackage: [ :package :base :sub |
		| upper header |
		upper := base asString asUppercase.
		header := self headerOf: upper under: #IdentityObject variables: '' in: package.
		self assert: 'a class of ', package, ' can not be called `', upper, '`: on a Mac and on Windows, where capitals in the names of files don''t count, its file would be that of ', base, '. Give it another name'
			equals: (self refusalOf: (ClassSave package: package definition: header comment: nil)).
		self assert: 'a package can not be called `', package asString asUppercase, '`: on a Mac and on Windows, where capitals in the names of files don''t count, its folder would be that of ', package, '. Give it another name'
			equals: (self refusalOf: (PackageDefinition name: package asString asUppercase asSymbol)).
		self assert: #classDefined equals: (PackageManager apply: (ClassSave package: package definition: header comment: nil)) kind.
		PackageManager apply: (ClassRemoval className: upper asSymbol) ]
]
