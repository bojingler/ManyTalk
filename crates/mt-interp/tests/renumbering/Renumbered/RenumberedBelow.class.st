"My own variables come after those of Renumbered, so each change there moves mine. Nothing uses spare: a change that gives me another variable takes it away."
Class {
	#name : #RenumberedBelow,
	#superclass : #Renumbered,
	#instVars : [ 'f', 'g', 'spare' ],
	#category : 'Renumbered'
}

{ #category : #initialization }
RenumberedBelow >> fill [
	super fill.
	f := 6. g := 7
]

{ #category : #running }
RenumberedBelow >> sum [
	f := f + 1.
	^ super sum * 100 + (f * g \\ 97)
]

{ #category : #accessing }
RenumberedBelow >> f [
	^ f
]
