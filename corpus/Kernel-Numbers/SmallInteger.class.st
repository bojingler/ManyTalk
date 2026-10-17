"I am the immediate representation of Integers in the range minVal to maxVal (at least 61 bits
on the first target; the exact width is implementation-defined and answered by maxVal). Results
outside the range are LargeIntegers; the two representations are one equality domain and
interchangeable in arithmetic (spec §1.8). I have no instance variables; the value lives in the
tagged reference."
Class {
	#name : #SmallInteger,
	#superclass : #Integer,
	#kind : #value,
	#domain : #numeric,
	#type : #immediate,
	#category : 'Kernel-Numbers'
}

{ #category : #constants }
SmallInteger class >> maxVal [
	"The largest SmallInteger."
	<primitive: #smallIntegerMaxVal>
	self primitiveFailed
]

{ #category : #constants }
SmallInteger class >> minVal [
	^ self maxVal negated - 1
]

{ #category : #testing }
SmallInteger >> isSmallInteger [
	^ true
]
