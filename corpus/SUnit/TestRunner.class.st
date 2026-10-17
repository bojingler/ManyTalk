"I run test classes and report on the Transcript: TestRunner runAll runs every concrete
TestCase subclass in the image, TestRunner runClass: aClass one class, and runClasses: a
collection of them. The result is a TestResult; every failure and error is listed with its
message, followed by the summary line. The conformance runner (manytalk test) uses the same
classes and additionally records the <conforms:> pragmas of the methods it ran."
Class {
	#name : #TestRunner,
	#superclass : #IdentityObject,
	#instVars : [ 'result' ],
	#category : 'SUnit'
}

{ #category : #running }
TestRunner class >> runAll [
	^ self new runClasses: (TestCase allSubclasses reject: [ :each | each isAbstract ])
]

{ #category : #running }
TestRunner class >> runClass: aTestCaseClass [
	^ self new runClasses: (Array with: aTestCaseClass)
]

{ #category : #initialization }
TestRunner >> initialize [
	result := TestResult new
]

{ #category : #accessing }
TestRunner >> result [
	^ result
]

{ #category : #running }
TestRunner >> runClasses: testCaseClasses [
	testCaseClasses do: [ :each | each buildSuite do: [ :testCase | result runCase: testCase ] ].
	self report.
	^ result
]

{ #category : #reporting }
TestRunner >> report [
	result failures do: [ :each | Transcript show: 'FAILURE '; print: each key; show: ': '; show: each value; cr ].
	result errors do: [ :each | Transcript show: 'ERROR '; print: each key; show: ': '; show: each value; cr ].
	Transcript print: result; cr; flush
]
