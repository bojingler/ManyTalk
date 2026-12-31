"A relation between variables that the planner keeps true, if no stronger one is against it. A subclass knows the
variables, and each way in which one of them can be computed from the others.
Ported from AbstractConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbConstraint,
	#superclass : #IdentityObject,
	#instVars : [ #strength ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #accessing }
DbConstraint >> strength [
	^ strength
]

{ #category : #'adding and removing' }
DbConstraint >> addConstraint [
	"Enter me into the graph, and try to satisfy me."
	self addToGraph.
	DbPlanner incrementalAdd: self
]

{ #category : #'adding and removing' }
DbConstraint >> destroyConstraint [
	"Take me out of the graph, whereupon others may be satisfied."
	self isSatisfied ifTrue: [ DbPlanner incrementalRemove: self ].
	self removeFromGraph.
	self release
]

{ #category : #'adding and removing' }
DbConstraint >> addToGraph [
	^ self subclassResponsibility
]

{ #category : #'adding and removing' }
DbConstraint >> removeFromGraph [
	^ self subclassResponsibility
]

{ #category : #'adding and removing' }
DbConstraint >> release [
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> chooseMethod: mark [
	"Decide whether I can be satisfied, and how: my output must not have the mark, and must be weaker than I am."
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> execute [
	"Compute my output. I am satisfied."
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> inputsDo: aBlock [
	"Evaluate aBlock with each of my inputs. I am satisfied."
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> inputsKnown: mark [
	"Whether each of my inputs is computed already, constant, or determined by no constraint."
	self inputsDo: [ :each |
		(each mark = mark or: [ each stay or: [ each determinedBy isNil ] ]) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #planning }
DbConstraint >> markUnsatisfied [
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> output [
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> recalculate [
	"Compute my output's walkabout strength and stay flag, and its value if it stays. I am satisfied."
	^ self subclassResponsibility
]

{ #category : #planning }
DbConstraint >> satisfy: mark [
	"Try to satisfy me. Answer the constraint that has to give way, or nil."
	| out overridden |
	self chooseMethod: mark.
	self isSatisfied ifFalse: [
		(strength sameAs: DbStrength required)
			ifTrue: [ self error: 'Failed to satisfy a required constraint' ].
		^ nil ].
	"The marks of the inputs let addPropagate:mark: notice a circle."
	self inputsDo: [ :each | each mark: mark ].
	out := self output.
	overridden := out determinedBy.
	overridden isNil ifFalse: [ overridden markUnsatisfied ].
	out determinedBy: self.
	(DbPlanner addPropagate: self mark: mark)
		ifFalse: [ self error: 'Constraints that go round in a circle' ].
	out mark: mark.
	^ overridden
]

{ #category : #testing }
DbConstraint >> isInput [
	"Whether my value comes from outside."
	^ false
]

{ #category : #testing }
DbConstraint >> isSatisfied [
	^ self subclassResponsibility
]
