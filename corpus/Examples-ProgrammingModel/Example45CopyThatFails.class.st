"Example 45 of spec §33.6: a field-for-field copy that fails, beside a copy whose hook fails after it
(§28.2).

shallowCopy is a field-for-field copy: it reads the fields, validates each for the domain the copy
would lie in, and then makes one allocation, with its contents in place. If a step fails there is no
object. copy is shallowCopy followed by the hook postCopy, which is a method like any other, sent to
an object that exists.

The example copies an ExampleDraft, whose hook enters the copy in an archive before it can fail:

- with a shared region selected, whose objects may hold only what every process may use, the
  draft's lines and archive are not admitted. shallowCopy and copy signal BoundaryViolation, no
  object exists, no hook has run, and the archive is empty;
- in the process's own domain the field-for-field copy succeeds and the hook then fails. copy
  answers nothing, but the archive holds the copy: a complete ordinary object, with every field of
  the original, its own identity and state its owner may write.

So a failed shallowCopy needs no repair. A hook that can fail does its checks first and tells others
about the copy last. See docs/understand/programming-model/45-copy-that-fails.md."
Class {
	#name : #Example45CopyThatFails,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example45CopyThatFails >> testACopyThatFailsAndAHookThatFailsAfterACopy [
	<conforms: 'E-33.6-45'>
	| archive draft shared answer left |
	archive := OrderedCollection new.
	draft := ExampleDraft title: 'report' archive: archive.
	"The field-for-field copy fails: no object, so no hook, with either selector."
	shared := SharedRegion create.
	self assert: #BoundaryViolation equals: (ExampleFault of: [ shared allocateDuring: [ draft shallowCopy ] ]).
	self assert: #BoundaryViolation equals: (ExampleFault of: [ shared allocateDuring: [ draft copy ] ]).
	self assert: archive isEmpty.
	"The copy succeeds and its hook fails: copy answers nothing, and the object is there."
	answer := [ draft copy ] on: Error do: [ :failure | failure return: failure messageText ].
	self assert: 'a draft without lines is not copied' equals: answer.
	self assert: 1 equals: archive size.
	left := archive first.
	self assert: left class == ExampleDraft.
	self deny: left == draft.
	self assert: 'report' equals: left title.
	self deny: left lines == draft lines.
	left title: 'abandoned'.
	self assert: 'report' equals: draft title.
	"With a line the hook completes, and copy answers what it entered."
	draft lines add: 'first'.
	self assert: draft copy == archive last.
	self assert: 2 equals: archive size
]
