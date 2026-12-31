"The points of the Mandelbrot set, their bits added up. Its size is the edge of the square. Shows: arithmetic with
floating-point numbers in three nested loops.
Ported from Mandelbrot.som of ""Are We Fast Yet"", which goes back to the Computer Language Benchmarks Game:
Copyright (c) 2004-2013 Brent Fulgham (BSD; LICENSES.md); contributed by Karl von Laudermann, modified by Jeremy
Echols, Detlef Reichl, Joseph LaFata, Peter Zotov and Stefan Marr."
Class {
	#name : #AwfyMandelbrot,
	#superclass : #AwfyBenchmark,
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyMandelbrot class >> benchmarkName [
	^ 'Mandelbrot'
]

{ #category : #describing }
AwfyMandelbrot class >> measuredSize [
	^ 500
]

{ #category : #running }
AwfyMandelbrot >> innerBenchmarkLoop: innerIterations [
	^ self verify: (self mandelbrot: innerIterations) inner: innerIterations
]

{ #category : #running }
AwfyMandelbrot >> verify: result inner: innerIterations [
	innerIterations = 1 ifTrue: [ ^ result = 128 ].
	innerIterations = 30 ifTrue: [ ^ result = 13243 ].
	innerIterations = 50 ifTrue: [ ^ result = 37233 ].
	innerIterations = 80 ifTrue: [ ^ result = 84972 ].
	innerIterations = 130 ifTrue: [ ^ result = 232154 ].
	innerIterations = 220 ifTrue: [ ^ result = 639352 ].
	innerIterations = 370 ifTrue: [ ^ result = 1785368 ].
	innerIterations = 500 ifTrue: [ ^ result = 3233055 ].
	innerIterations = 600 ifTrue: [ ^ result = 4605659 ].
	innerIterations = 750 ifTrue: [ ^ result = 7201862 ].
	innerIterations = 1000 ifTrue: [ ^ result = 12761391 ].
	innerIterations = 1700 ifTrue: [ ^ result = 36933170 ].
	innerIterations = 2800 ifTrue: [ ^ result = 99817673 ].
	^ self noResultFor: innerIterations found: result
]

{ #category : #private }
AwfyMandelbrot >> mandelbrot: size [
	| var sum var byteAcc var bitNum var y |
	sum := 0.
	byteAcc := 0.
	bitNum := 0.
	y := 0.
	[ y < size ] whileTrue: [
		| ci var x |
		ci := 2.0 * y / size - 1.0.
		x := 0.
		[ x < size ] whileTrue: [
			| var zrzr var zi var zizi cr var escape var z var notDone |
			zrzr := 0.0.
			zi := 0.0.
			zizi := 0.0.
			cr := 2.0 * x / size - 1.5.
			z := 0.
			notDone := true.
			escape := 0.
			[ notDone and: [ z < 50 ] ] whileTrue: [
				| zr |
				zr := zrzr - zizi + cr.
				zi := 2.0 * zr * zi + ci.
				zrzr := zr * zr.
				zizi := zi * zi.
				zrzr + zizi > 4.0 ifTrue: [
					notDone := false.
					escape := 1 ].
				z := z + 1 ].
			byteAcc := (byteAcc bitShift: 1) + escape.
			bitNum := bitNum + 1.
			"The two cases are alike, but in blocks of their own the shift is left out where it isn't needed."
			bitNum = 8
				ifTrue: [
					sum := sum + byteAcc.
					byteAcc := 0.
					bitNum := 0 ]
				ifFalse: [
					x = (size - 1) ifTrue: [
						byteAcc := byteAcc bitShift: 8 - bitNum.
						sum := sum + byteAcc.
						byteAcc := 0.
						bitNum := 0 ] ].
			x := x + 1 ].
		y := y + 1 ].
	^ sum
]
