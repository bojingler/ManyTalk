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
		#('*Shop-Core-asking' 'Object >> c' 'Shop' 'Kernel-Objects' 'Object >> c: Shop adds this method to a class of Kernel-Objects, so its category has to name Shop, and `*Shop-Core-asking` names Shop-Core, the longest name of a package that is there. Write { #category : #''*Shop-asking'' }')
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
	self assert: (refusal text beginsWith: '`*kernel-actors-probe` names no package that the image has (capitals count), and the method would get into no file').
	self deny: (SystemChangeFixture includesSelector: #categoryProbe).
	#('*Kernel-Actors-probe' '*Kernel-Actors' '*Kernel-Tests-probe' 'probes') do: [ :each |
		self deny: (save value: each) isRefusal.
		self assert: each equals: (SystemChangeFixture compiledMethodAt: #categoryProbe) category asString ]
]
