"Which package a method belongs to: the one that its category names, *Package or *Package-protocol, and the class's for a category without a star. Package class decides what a category names, for the registry of dependents, PackageManager, the tool sessions and the sources' writer, by the image builder's rule; the tables here are those of mt-syntax's a_category_names_the_longest_package_there_is and mt-boot's a_category_that_names_another_package_is_refused_with_the_one_to_write, word for word. A star that names no package is saved as it is, and the sources' writer says that no file has the method."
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
PackageCategoryTest >> testTheKernelExtendsUnderAPackagesNameAlone [
	"No package that somebody defines takes a method of the kernel's: none stands in a category with more than a package's name behind the star, as *Shop-accessing has. SourcesWriter formerFilesOf:for:only: counts on it, for the kernel's files are not its to write."
	| found |
	found := OrderedCollection new.
	Smalltalk allClasses do: [ :class | { class. Behavior classOf: class } do: [ :behavior |
		(Behavior methodDictionaryOf: behavior) valuesDo: [ :method | | category |
			category := (method category ifNil: [ '' ]) asString.
			((category beginsWith: '*') and: [ (PackageManager includesPackage: (category copyFrom: 2 to: category size) asSymbol) not and: [
				(SystemChangeNotifier lastWriterOf: (Behavior nameOf: class) side: (behavior == class ifTrue: [ #instance ] ifFalse: [ #class ]) selector: method selector) isNil ] ]) ifTrue: [
					found add: (Behavior nameOf: behavior) asString, ' >> ', method selector asString, ' in ', category ] ] ] ].
	self assert: #() asArray equals: found asArray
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
	"The refusal of aCodeChange, which has to be one."
	| answer |
	answer := PackageManager apply: aCodeChange ifRefused: [ :each | each ].
	self assert: answer isRefusal.
	self assert: #refused equals: answer tag.
	^ answer text
]

{ #category : #tests }
PackageCategoryTest >> testTheRemovalOfAPackageNamesWhatGoesWithItsFolder [
	"Its methods on other packages' classes stand in the folder that is deleted by hand afterwards. Nothing had said so."
	| name var result |
	name := #'Kernel-Tests-ProbeA'.
	[ PackageManager apply: (PackageDefinition name: name requires: #(#'Kernel-Objects') comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ].
	PackageManager apply: (MethodSave className: #SystemChangeFixture side: #instance source: 'categoryProbe ^ 1' category: '*Kernel-Tests-ProbeA-x' epoch: nil) ifRefused: [ :refusal | self fail: refusal text ].
	result := PackageManager apply: (PackageRemoval name: name) ifRefused: [ :refusal | self fail: refusal text ].
	self deny: result isRefusal.
	self assert: #('A method on classes of other packages goes with its folder: SystemChangeFixture >> categoryProbe in `*Kernel-Tests-ProbeA-x`. Save it in a category of another package if you want to keep it') asArray equals: result warnings asArray.
	self deny: (PackageManager packageNames includes: name).
	self assert: (SystemChangeFixture includesSelector: #categoryProbe) ]
		ensure: [ PackageManager apply: (PackageRemoval name: name) ifRefused: [ :refusal | nil ] ]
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
PackageCategoryTest >> testAPackageThatTakesMethodsIsRefusedForTheToolsAlone [
	"*Shop-Core-x is Shop's as long as there is no Shop-Core. Who defines that one in the browser or with Claude is asked to save the method first, since the two can ask. A program is not stopped by it, nor is who defines again what was just removed: the answer says which methods go over."
	| shop core category define remove save words |
	shop := 'Kernel-Tests-ProbeA'.
	core := shop, '-Core'.
	category := '*', core, '-x'.
	define := [ :name :tools | | definition |
		definition := PackageDefinition name: name asSymbol requires: #(#'Kernel-Objects') comment: nil.
		tools ifTrue: [ PackageManager apply: definition origin: nil filesFollow: false ifRefused: [ :refusal | refusal ] ] ifFalse: [ PackageManager apply: definition ] ].
	remove := [ :name | PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :refusal | refusal ] ].
	save := [ :aCategory | PackageManager apply: (MethodSave className: #SystemChangeFixture side: #instance source: 'categoryProbe ^ 1' category: aCategory epoch: nil) ifRefused: [ :refusal | self fail: refusal text ] ].
	words := core, ' takes a method from another package, since a category names the longest name of a package that there is: SystemChangeFixture >> categoryProbe in `', category, '`, which `*', shop, '-x` leaves where it is. It stays in its file until a save moves it'.
	[ | var answer |
	define value: shop value: false.
	save value: category.
	answer := define value: core value: true.
	self assert: 'a package ', core, ' would take a method from another one, since a category names the longest name of a package that there is. Save first SystemChangeFixture >> categoryProbe under `*', shop, '-x` instead of `', category, '`. What belongs to ', core, ' gets its category back once the package is there' equals: answer text.
	self deny: (PackageManager includesPackage: core asSymbol).
	answer := define value: core value: false.
	self assert: { words } equals: answer warnings asArray.
	self assert: (answer printString endsWith: words).
	"Just removed, and defined again with the tools."
	self deny: (remove value: core) isRefusal.
	answer := define value: core value: true.
	self deny: answer isRefusal.
	self assert: { words } equals: answer warnings asArray.
	"Nothing to take, nothing to say."
	save value: '*', shop, '-x'.
	remove value: core.
	self assert: #() asArray equals: (define value: core value: true) warnings asArray ]
		ensure: [ remove value: core. remove value: shop ]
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
	self assert: (refused value: '''a'', ''b''' value: 'text ^ ''one  two''').
	self assert: (refused value: '''a''' value: 'text ^ ''one two''').
	self assert: (refused value: '''a''' value: 'other ^ ''one  two''').
	self assert: (PackageManager apply: (ClassSave package: #'Category-ProbeA' definition: (header value: '''a''') comment: 'A probe.') origin: nil filesFollow: false ifRefused: [ :refusal | refusal ]) isRefusal ]
		ensure: [
			PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: #'Category-ProbeA') ifRefused: [ :refusal | nil ] ]
]
