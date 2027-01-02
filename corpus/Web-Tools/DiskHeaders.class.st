"I am the class headers among the files that a session takes into the image (ToolSession, code.loadFromDisk; ADR-035
K.8), as far as they give a class that exists other instance variables (§28.3, D274). A header in a file says neither
whether the values of a variable that it leaves out may go, nor whether a variable it has is a missing one under
another name. So each is classified first (PackageManager classify:package:renamed:against:, which changes nothing), and
where somebody has to say something I have a question. As long as I have one, nothing of any file is taken in.

- renamed — what the request says already: a class's name to the { old. new } of its variables that only get another
  name, #() where none does; removed — a class's name to the { name. count } of those whose values may go, each with
  the number of objects that somebody was told.
- targets — the { path. target } that are to be taken in (SourcesWriter >> targetsOfFile:base:disk:); methods — those of each
  method, by its key (keyOfTarget:); classes — the names of the classes whose headers are among them.
- judge — answers why a method { path. target } that would come along can't be taken in, a sentence, or nil.
- headers — a class's name to { path. target. Classification. changes. saved. gone. along }: along the { path. target } of saved; changes the VariableChanges whose
  users are only the methods that no file corrects, or nil where the variables stay as they are; saved the methods of
  the files that come along with the header, as a ClassUpdate takes them; gone the targets of those that the
  files no longer have.
- carried — the keys of the methods that came along, which nobody has to save again.
- results — the CodeChangeResults of the headers that were taken in."
Class {
	#name : #DiskHeaders,
	#superclass : #IdentityObject,
	#instVars : [ 'renamed', 'removed', 'targets', 'methods', 'classes', 'headers', 'carried', 'results', 'judge' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
DiskHeaders class >> saidBy: aDictionary [
	"One with what the arguments of a request say: renamed, { class: { old: new } }, and removed, { class: { name: count }
	}; nil where either is of another form."
	| renamed removed |
	renamed := self pairsIn: (aDictionary at: 'renamed' ifAbsent: [ nil ]) each: [ :value | value isKindOf: String ].
	removed := self pairsIn: (aDictionary at: 'removed' ifAbsent: [ nil ]) each: [ :value | value isInteger and: [ value >= 0 ] ].
	(renamed isNil or: [ removed isNil ]) ifTrue: [ ^ nil ].
	^ self new setRenamed: renamed removed: removed
]

{ #category : #private }
DiskHeaders class >> pairsIn: anObject each: aBlock [
	"{ class: { name: value } } as a Dictionary from a class's name to { name. value } pairs, empty for nil; nil
	for anything else."
	| pairs |
	pairs := Dictionary new.
	anObject isNil ifTrue: [ ^ pairs ].
	(anObject isKindOf: Dictionary) ifFalse: [ ^ nil ].
	anObject keysAndValuesDo: [ :class :names |
		((names isKindOf: Dictionary) and: [ names values allSatisfy: aBlock ]) ifFalse: [ ^ nil ].
		pairs at: class put: (names associations collect: [ :each | { each key asSymbol. each value } ]) asArray ].
	^ pairs
]

{ #category : #initialization }
DiskHeaders >> setRenamed: aDictionary removed: anotherDictionary [
	renamed := aDictionary.
	removed := anotherDictionary.
	targets := #().
	methods := Dictionary new.
	classes := Set new.
	headers := Dictionary new.
	carried := Set new.
	results := OrderedCollection new
]

{ #category : #initialization }
DiskHeaders >> judging: aBlock [
	judge := aBlock
]

{ #category : #accessing }
DiskHeaders >> targets: somePairs [
	"Classify the headers among somePairs, { path. target } each."
	targets := somePairs.
	methods := Dictionary new.
	classes := Set new.
	somePairs do: [ :pair | | target |
		target := pair at: 2.
		(self class keyOfTarget: target) ifNotNil: [ :key | (methods at: key ifAbsentPut: [ OrderedCollection new ]) add: pair ].
		((target at: 2) == #class and: [ (target at: 7) notNil ]) ifTrue: [ classes add: (target at: 3) asSymbol ] ].
	somePairs do: [ :pair | self classify: (pair at: 2) path: (pair at: 1) ]
]

{ #category : #accessing }
DiskHeaders >> classify: aTarget path: aPath [
	"Note what the header aTarget in aPath would do to the class that exists; nothing for another target, a class that is
	new or gone, and a text that reads as no header, whose refusal the change itself has."
	| name class definition |
	((aTarget at: 2) == #class and: [ (aTarget at: 7) notNil ]) ifFalse: [ ^ self ].
	name := aTarget at: 3.
	class := Smalltalk at: name asSymbol ifAbsent: [ nil ].
	(class ~~ nil and: [ Behavior isClass: class ]) ifFalse: [ ^ self ].
	definition := [ ClassDefinitionReader read: ((SourcesWriter commentAndDefinitionOf: (aTarget at: 7)) at: 2) ] on: Error do: [ :error | error return: nil ].
	definition isNil ifTrue: [ ^ self ].
	([ PackageManager classify: definition package: nil renamed: (self renamedOf: name) against: class ] on: Error do: [ :error | error return: nil ])
		ifNotNil: [ :classification | headers at: name put: { aPath. aTarget. classification }, (self along: classification changes) ]
]

{ #category : #private }
DiskHeaders >> along: aVariableChangesOrNil [
	"{ changes. saved. gone. along } of a header (the class comment). A method into which the new name comes by itself, of a class below that
	has a header of its own here, doesn't come along: the files' version of it may use what only that header brings. The new name
	comes into the image's version first, and the files' one comes along with its own class."
	| saved gone missing keys alongside |
	aVariableChangesOrNil isNil ifTrue: [ ^ { nil. #(). #(). #() } ].
	saved := OrderedCollection new.
	alongside := OrderedCollection new.
	gone := OrderedCollection new.
	missing := OrderedCollection new.
	keys := Set new.
	aVariableChangesOrNil users, (aVariableChangesOrNil methods reject: [ :each | (each at: 1) ~~ aVariableChangesOrNil className and: [ self hasHeaderOf: (each at: 1) ] ]) do: [ :each |
		| key found |
		key := self class keyOf: each.
		found := methods at: key ifAbsent: [ #() ].
		found isEmpty
			ifTrue: [ each size > 3 ifTrue: [ missing add: each ] ]
			ifFalse: [
				(keys includes: key) ifFalse: [
					keys add: key.
					(found detect: [ :pair | ((pair at: 2) at: 7) notNil ] ifNone: [ nil ])
						ifNil: [ gone add: found first ]
						ifNotNil: [ :pair |
							| target |
							target := pair at: 2.
							alongside add: pair.
							saved add: { (target at: 4) asSymbol. target at: 7. (target at: 8) ifNotNil: [ :category | category asSymbol ]. (target at: 3) asSymbol } ] ] ] ].
	^ {
		aVariableChangesOrNil
			objects: aVariableChangesOrNil objects
			held: aVariableChangesOrNil held
			users: missing
			methods: (aVariableChangesOrNil methods reject: [ :each | keys includes: (self class keyOf: each) ]).
		saved asArray.
		gone asArray.
		alongside asArray }
]

{ #category : #private }
DiskHeaders >> hasHeaderOf: aClassName [
	"Whether the files have a changed header of the class aClassName."
	^ classes includes: aClassName asSymbol
]

{ #category : #accessing }
DiskHeaders class >> keyOf: anArray [
	"'Account instance fee' of { className. side. selector ... }."
	^ (anArray at: 1) asString, ' ', (anArray at: 2) asString, ' ', (anArray at: 3) asString
]

{ #category : #accessing }
DiskHeaders class >> keyOfTarget: aTarget [
	"The same of a method's target, nil for another one."
	^ (aTarget at: 2) == #method ifTrue: [ self keyOf: { aTarget at: 3. aTarget at: 4. aTarget at: 5 } ] ifFalse: [ nil ]
]

{ #category : #accessing }
DiskHeaders >> strangers [
	"The names of the classes of which the request says something and none of whose headers is here, sorted."
	^ ((renamed keys, removed keys) reject: [ :each | headers includesKey: each ]) asSet asArray sorted
]

{ #category : #accessing }
DiskHeaders >> renamedOf: aName [
	"The { old. new } pairs of the class aName, or nil where the request says nothing."
	^ renamed at: aName ifAbsent: [ nil ]
]

{ #category : #accessing }
DiskHeaders >> removedOf: aName [
	"The { name. count } pairs of the class aName."
	^ removed at: aName ifAbsent: [ #() ]
]

{ #category : #accessing }
DiskHeaders >> headerOf: aName [
	"The header of the class aName (the class comment). One that was refused as it was classified is classified again: it may
	go once another one is taken in."
	| header |
	header := headers at: aName ifAbsent: [ ^ nil ].
	((header at: 4) isNil and: [ (header at: 3) kind == #refused ]) ifFalse: [ ^ header ].
	self classify: (header at: 2) path: (header at: 1).
	^ headers at: aName
]

{ #category : #accessing }
DiskHeaders >> questions [
	"What somebody has to say before anything is taken in: { path. className. text. VariableChanges or nil } each, in the
	order of the files."
	| found |
	found := OrderedCollection new.
	targets do: [ :pair |
		| target |
		target := pair at: 2.
		((target at: 2) == #class and: [ (headers includesKey: (target at: 3)) and: [ (target at: 7) notNil ] ]) ifTrue: [
			(self questionOf: (target at: 3)) ifNotNil: [ :text | found add: { pair at: 1. target at: 3. text. (headers at: (target at: 3)) at: 4 } ] ] ].
	^ found asArray
]

{ #category : #accessing }
DiskHeaders >> questionOf: aName [
	"The question that the header of the class aName leaves open, a sentence for whoever asks the user and sends
	the request again, or nil."
	| header changes losses |
	header := headers at: aName ifAbsent: [ ^ nil ].
	changes := header at: 4.
	changes isNil ifTrue: [
		^ ((renamed includesKey: aName) and: [ (header at: 3) kind == #refused ]) ifTrue: [ aName, ': ', ((header at: 3) reason ifNil: [ (header at: 3) text ]) ] ifFalse: [ nil ] ].
	losses := changes lossesBeyond: (self removedOf: aName).
	changes isOpen ifTrue: [ ^ self textOfOpen: changes losses: losses in: (header at: 1) ].
	"A header that is refused for its methods takes nothing away."
	(losses isEmpty or: [ changes users notEmpty or: [ (self problemAlong: header) notNil ] ]) ifTrue: [ ^ nil ].
	^ aName, ' in ', (header at: 1), ' no longer has ', (VariableChanges textOfNames: (losses collect: [ :each | each at: 1 ])), '. '
		, (VariableChanges textOfLosses: losses), ', which would be gone. Tell the user. If they may go, send this again with '
		, (self textOfRemoved: losses class: aName), '. If not, put the variable back into the file, or leave the file out'
]

{ #category : #private }
DiskHeaders >> textOfOpen: changes losses: losses in: aPath [
	"Nobody has said whether a variable that the file has is a missing one under another name."
	| name old new |
	name := changes className asString.
	old := changes removed first asString.
	new := changes added first asString.
	^ name, ' in ', aPath, ' loses ', (VariableChanges textOfNames: changes removed), ' and gets ', (VariableChanges textOfNames: changes added)
		, ', and nobody has said whether one of them is the same under another name. Ask the user. If `', new, '` is the new name of `', old
		, '`, send this again with "renamed": {"', name, '": {"', old, '": "', new, '"}}, and its values stay. If none is, with "renamed": {"', name, '": {}}'
		, (losses isEmpty
			ifTrue: [ ': no object has a value there' ]
			ifFalse: [ ' and ', (self textOfRemoved: losses class: name), ': ', (VariableChanges textOfLosses: losses), ', which are gone then' ])
]

{ #category : #private }
DiskHeaders >> textOfRemoved: losses class: aName [
	"What the request has to say of values that may go."
	^ '"removed": {"', aName, '": {', (PackageManager textOfPairs: losses format: [ :name :count | '"', name, '": ', count ]), '}}'
]

{ #category : #accessing }
DiskHeaders >> refusalOf: aName [
	"Why the header of the class aName can't be taken in with what the files have, a sentence, or nil: a method that they leave
	as it is uses what goes, or can't get a new name by itself; or what goes with it has become more meanwhile."
	| header changes gone stuck texts |
	header := headers at: aName ifAbsent: [ ^ nil ].
	changes := header at: 4.
	(self problemAlong: header) ifNotNil: [ :text | ^ text, '. This method comes with the header, which stays out with it' ].
	(changes isNil or: [ changes isOpen or: [ changes users isEmpty ] ]) ifTrue: [ ^ self questionOf: aName ].
	gone := changes users select: [ :each | (each at: 5) isNil ].
	stuck := changes users reject: [ :each | (each at: 5) isNil ].
	texts := OrderedCollection new.
	gone isEmpty ifFalse: [
		| names methods |
		names := (gone collect: [ :each | each at: 4 ]) asSet asArray sorted.
		methods := (gone collect: [ :each | VariableChanges textOfMethod: each ]) asSet asArray sorted.
		texts add: (VariableChanges textOf: methods), (methods size = 1 ifTrue: [ ' still uses ' ] ifFalse: [ ' still use ' ]), (VariableChanges textOfNames: names) ].
	stuck do: [ :each | texts add: (VariableChanges textOfMethod: each), ' ', (each at: 5) ].
	^ (texts inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text, '; ', each ] ])
		, '. Correct ', (changes users size = 1 ifTrue: [ 'it in its file too, and take both in together' ] ifFalse: [ 'them in their files too, and take all of it in together' ])
]

{ #category : #private }
DiskHeaders >> problemAlong: aHeader [
	"Why a method that comes with aHeader can't be taken in, or nil."
	judge isNil ifTrue: [ ^ nil ].
	(aHeader at: 7) do: [ :pair | (judge value: pair) ifNotNil: [ :text | ^ text ] ].
	^ nil
]

{ #category : #testing }
DiskHeaders >> isOpen: aName among: aNumber [
	"Whether nobody can tell yet that the header of the class aName is taken in, one of aNumber headers and package records: the class is new, methods come along with the header, or PackageManager would refuse it, unless another one clears the way."
	| header |
	header := headers at: aName ifAbsent: [ ^ true ].
	(header at: 4) isNil ifFalse: [ ^ (header at: 5) notEmpty ].
	^ aNumber > 1 and: [ ((header at: 3) isNoChange or: [ (header at: 3) isOrdinary ]) not ]
]

{ #category : #accessing }
DiskHeaders >> refusalOfItself: aName [
	"Why PackageManager refuses the header of the class aName whatever its methods are, in the words that it answers then, or nil; for the only header that is taken in, since another one may clear the way."
	| header classification refusal |
	header := headers at: aName ifAbsent: [ ^ nil ].
	classification := header at: 3.
	((header at: 4) notNil or: [ classification isNoChange or: [ classification isOrdinary ] ]) ifTrue: [ ^ nil ].
	refusal := CodeChangeRefusal refusedBy: classification.
	^ refusal tag asString, ': ', (refusal text ifNil: [ 'refused' ]) asString
]

{ #category : #accessing }
DiskHeaders >> newNames [
	"The methods into which a variable's new name comes by itself, for the headers that can be taken in: { className. side. selector } each."
	| found |
	found := OrderedCollection new.
	headers keysAndValuesDo: [ :name :header |
		((header at: 4) notNil and: [ (self refusalOf: name) isNil ]) ifTrue: [ found addAll: (header at: 4) methods ] ].
	^ found asArray
]

{ #category : #accessing }
DiskHeaders >> plans [
	"What taking the headers in does to the objects, for somebody who is asked about the files: { path. className. sentence.
	whether it is taken in. the { name. count } of the values that go with it } for each that changes the variables."
	| found |
	found := OrderedCollection new.
	targets do: [ :pair |
		(headers at: ((pair at: 2) at: 3) ifAbsent: [ nil ]) ifNotNil: [ :header |
			((header at: 2) == (pair at: 2) and: [ (header at: 4) notNil ]) ifTrue: [
				| refusal |
				refusal := self refusalOf: ((pair at: 2) at: 3).
				found add: {
					pair at: 1.
					(pair at: 2) at: 3.
					refusal ifNil: [ (header at: 4) plan, (self textOfNewNames: header) ].
					refusal isNil.
					refusal isNil ifTrue: [ (header at: 4) lossesBeyond: #() ] ifFalse: [ #() ] } ] ] ].
	^ found asArray
]

{ #category : #private }
DiskHeaders >> textOfNewNames: aHeader [
	"Which methods get a variable's new name by themselves, and are written."
	| methods |
	methods := (aHeader at: 4) methods.
	^ methods isEmpty ifTrue: [ '' ] ifFalse: [ '. The new name comes into ', (VariableChanges textOfMethods: methods), ', and into ', (methods size = 1 ifTrue: [ 'its file' ] ifFalse: [ 'their files' ]) ]
]

{ #category : #accessing }
DiskHeaders >> changeOf: aName comment: aStringOrNil definition: aString [
	"The change that takes the header of the class aName in, with the methods that come along."
	| header |
	header := headers at: aName ifAbsent: [ nil ].
	^ ClassUpdate
		className: aName asSymbol
		definition: aString
		comment: aStringOrNil
		methods: (header isNil ifTrue: [ #() ] ifFalse: [ header at: 5 ])
		renamed: (self renamedOf: aName)
		removed: (self removedOf: aName)
]

{ #category : #accessing }
DiskHeaders >> took: aName result: aCodeChangeResult [
	"The header of the class aName is taken in."
	(headers at: aName ifAbsent: [ nil ]) ifNotNil: [ :header |
		(header at: 5) do: [ :each |
			carried add: (self class keyOf: { each at: 4. each at: 1. (Parser parseMethod: (each at: 2)) selector }) ] ].
	aCodeChangeResult changes isNil ifFalse: [ results add: aCodeChangeResult ]
]

{ #category : #testing }
DiskHeaders >> hasTaken: aTarget [
	"Whether the method of aTarget came along with a header."
	^ carried includes: (self class keyOfTarget: aTarget)
]

{ #category : #accessing }
DiskHeaders >> results [
	^ results asArray
]
