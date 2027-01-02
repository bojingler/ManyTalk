"Sentences of the specification on processes, what crosses to them, tasks and scopes (§6 to §10) that no row of the conformance matrix asks for; see SentenceTest."
Class {
	#name : #SentencesOnProcessesTest,
	#superclass : #SentenceTest,
	#category : 'Conformance-Sentences'
}

{ #category : #tests }
SentencesOnProcessesTest >> testWhatAChildGetsOfItsCreator [
	"§6.2 to §6.5."
	self
		sentence: '§6.2 a child has the dynamic bindings of its creation'
		program: [
			SentenceBindings dyn: 1 during: [ | f |
				f := [ SentenceBindings dyn ] future. SentenceBindings dyn: 2 during: [ f value ] ] ]
		answers: '1'.
	self
		sentence: '§6.2 also once the creator has left their extent'
		program: [
			| go f |
			go := SharedStorage size: 1 initial: false.
			f := SentenceBindings dyn: 1 during: [
				[ [ go at: 1 ] whileFalse: [ Processor yield ]. SentenceBindings dyn ] future ].
			go at: 1 put: true. { f value. SentenceBindings dyn } ]
		answers: '#(1 0)'.
	self
		sentence: '§6.3 a child''s own extent is its own'
		program: [
			SentenceBindings dyn: 1 during: [
				{ [ SentenceBindings dyn: 5 during: [ SentenceBindings dyn ] ] future value. SentenceBindings dyn } ] ]
		answers: '#(5 1)'.
	self
		sentence: '§6.2 the children of a collection have them too'
		program: [ SentenceBindings dyn: 4 during: [ (#(1 2) parallelCollect: [ :i | SentenceBindings dyn ]) asArray ] ]
		answers: '#(4 4)'.
	self
		sentence: '§6.4 a process-local binding begins anew in a child'
		program: [
			SentenceBindings loc: 9. { [ SentenceBindings loc ] future value. SentenceBindings loc } ]
		answers: '#(1 9)'.
	self
		sentence: '§6.4 so does one with a rule'
		program: [
			SentenceBindings fresh: 9. { [ SentenceBindings fresh ] future value. SentenceBindings fresh } ]
		answers: '#(1 9)'.
	self
		sentence: '§4.9.1 a class variable that all processes write takes only what may be shared'
		program: [
			{ (SentenceTest errorOf: [ SentenceBindings cell: (SentenceThing with: 1) ]). SentenceBindings cell } ]
		answers: '#(#BoundaryViolation 0)'.
	self
		sentence: '§6.4 a failed rule is asked again'
		program: [
			| n c a |
			n := SharedStorage size: 1 initial: 0.
			c := ProcessLocal fresh: [ n at: 1 put: (n at: 1) + 1. (n at: 1) = 1 ifTrue: [ Error signal: 'once' ]. 7 ].
			a := [ c value ] on: Error do: [ :e | e return: #failed ]. { a. c value. n at: 1 } ]
		answers: '#(#failed 7 2)'.
	self
		sentence: '§6.4 a rollback takes an initialization back'
		program: [
			| n c |
			n := SharedStorage size: 1 initial: 0. c := ProcessLocal fresh: [ 7 ].
			[ Transaction atomic: [ c value. Error signal: 'x' ] ] on: Error do: [ :e | e return: nil ].
			{ c isBound. c value. c isBound } ]
		answers: '#(false 7 true)'.
	self
		sentence: '§6.4 a rule with an effect runs outside a transaction and is refused inside'
		program: [
			| c a |
			c := ProcessLocal fresh: [ OwnedRegion create class name ].
			a := [ Transaction atomic: [ c value ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
			{ a. c isBound. c value } ]
		answers: '#(#refused false #OwnedRegion)'.
	self
		sentence: '§6.4 a rule may signal and be resumed'
		program: [
			| c |
			c := ProcessLocal fresh: [ (Warning signal: 'w') , 'x' ].
			[ c value ] on: Warning do: [ :e | e resume: 'a' ] ]
		answers: '''ax'''.
	self
		sentence: '§6.5 the creator hears of a child''s failure where it waits'
		program: [
			| seen var f |
			seen := SharedStorage size: 1 initial: 0.
			[
				f := [ Error signal: 'child' ] future. 1000 timesRepeat: [ Processor yield ] ] on: Error do: [ :e | seen at: 1 put: 1 ].
			{ seen at: 1. [ f value ] on: Error do: [ :e | e return: #atTheWait ] } ]
		answers: '#(0 #atTheWait)'
]

{ #category : #tests }
SentencesOnProcessesTest >> testCaptures [
	"§6.8, §7.5."
	self
		sentence: '§6.8.2 the number of arguments is checked before acceptance'
		program: [
			{
				SentenceTest errorOf: [ [ :x | 1 ] future ]. SentenceTest errorOf: [ Task execute: [ :x | 1 ] ].
				TaskScope run: [ :s | (SentenceTest errorOf: [ s fork: [ :a :b :c | 1 ] ]) ] } ]
		answers: '#(#InvalidArgument #InvalidArgument #InvalidArgument)'.
	self
		sentence: '§6.8.2 also where the input is empty'
		program: [
			{
				SentenceTest errorOf: [ #() parallelCollect: [ :a :b :c | 1 ] ].
				SentenceTest errorOf: [ #() parallelDo: [ 1 ] ].
				SentenceTest errorOf: [ #() parallelReduce: [ :a | a ] initial: 0 ].
				SentenceTest errorOf: [ #() parallelCollectTransfer: [ 1 ] ] } ]
		answers: '#(#InvalidArgument #InvalidArgument #InvalidArgument #InvalidArgument)'.
	self
		sentence: '§6.8.3 a receiver that the block doesn''t name isn''t captured'
		program: [ (SentenceThing with: 1) blockOfNothing future value ]
		answers: '5'.
	self
		sentence: '§6.8.3 one that it names is'
		program: [ (SentenceTest errorOf: [ (SentenceThing with: 1) blockOfMe future ]) ]
		answers: '#BoundaryViolation'.
	self
		sentence: '§6.8.5 a snapshot is private on both sides'
		program: [
			| var n go f |
			n := 1. go := SharedStorage size: 1 initial: false.
			f := [
				[ go at: 1 ] whileFalse: [ Processor yield ]. n := n + 10. n ] futureUnder: (CapturePlan snapshotting: #(n)).
			n := 5. go at: 1 put: true. { f value. n } ]
		answers: '#(11 5)'.
	self
		sentence: '§6.8.6 each invocation has a cell of its own'
		program: [
			| var n |
			n := 0.
			(#(1 2 3) parallelCollect: [ :i | n := n + i. n ] under: (CapturePlan snapshotting: #(n))) asArray , { n } ]
		answers: '#(1 2 3 0)'.
	self
		sentence: '§6.8.8 no return to a home of another process, although it lives'
		program: [
			SentenceThing run: [
				[
					[ :x | x ] value: ([ SentenceThing returner value ] on: CannotReturn do: [ :e | e return: #no ]) ] future value ] ]
		answers: '#(#no)'.
	self
		sentence: '§7.5 descriptors and requests cross'
		program: [
			| r o f q u a d |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 2 ].
			f := r registerRangeOf: o from: 1 length: 2. q := BorrowRequest exclusive: f. d := r descriptor.
			a := AllocationRequest into: r named: #g. u := TransferUnit define: OwnedRegion create.
			{
				SentenceTest errorOf: [ [ f class name ] future value ].
				SentenceTest errorOf: [ [ q class name ] future value ].
				SentenceTest errorOf: [ [ d class name ] future value ].
				SentenceTest errorOf: [ [ a class name ] future value ].
				SentenceTest errorOf: [ [ u class name ] future value ] } ]
		answers: '#(#none #none #none #none #none)'.
	self
		sentence: '§7.5 what bears authority doesn''t'
		program: [
			| r k e t |
			r := OwnedRegion create. k := r control. e := TransferReceiver new.
			t := TransferArgument root: nil unit: (TransferUnit define: OwnedRegion create).
			{
				SentenceTest errorOf: [ [ r ] future ]. SentenceTest errorOf: [ [ k ] future ].
				SentenceTest errorOf: [ [ t ] future ].
				[ [ e claim. #claimed ] on: Error do: [ :x | x return: x class name ] ] future value } ]
		answers: '#(#BoundaryViolation #BoundaryViolation #BoundaryViolation #OwnershipError)'
]

{ #category : #tests }
SentencesOnProcessesTest >> testSafeCallables [
	"§6.9."
	self
		sentence: '§6.9.3 what no safe callable takes along'
		program: [
			| var n o r s |
			n := 1. o := SentenceThing with: 1. r := OwnedRegion create. s := [ 1 ].
			{
				SentenceTest errorOf: [ [ n ] perform: #asSafeCallable ].
				SentenceTest errorOf: [ [ o ] asSafeCallable ]. SentenceTest errorOf: [ [ r ] asSafeCallable ].
				SentenceTest errorOf: [ [ s ] asSafeCallable ].
				SentenceTest errorOf: [ SentenceThing returner asSafeCallable ].
				SentenceTest errorOf: [ (SentenceThing with: 1) blockOfMe asSafeCallable ] } ]
		answers: '#(#InvalidCapture #InvalidCapture #InvalidCapture #InvalidCapture #InvalidCapture #InvalidCapture)'.
	self
		sentence: '§6.9.4 each invocation begins with the template'
		program: [
			| var n c |
			n := 1. c := [ n := n + 1. n ] asSafeCallableUnder: (CapturePlan snapshotting: #(n)). n := 50.
			{ c value. c value. n } ]
		answers: '#(2 2 50)'.
	self
		sentence: '§6.9.4 the blocks in it share the invocation''s cell'
		program: [
			| var n c |
			n := 1.
			c := [ | up |
				up := [ n := n + 1 ]. up value. up value. n ] asSafeCallableUnder: (CapturePlan snapshotting: #(n)).
			{ c value. c value } ]
		answers: '#(3 3)'.
	self
		sentence: '§6.9.5 it runs in the process that calls it, with its bindings'
		program: [
			| c |
			c := [ { Processor activeProcess name. SentenceBindings dyn } asString ] asSafeCallable.
			Processor activeProcess name: 'outer'.
			SentenceBindings dyn: 3 during: [ [ Processor activeProcess name: 'child'. c value ] future value ] ]
		answers: '''#(''''child'''' 3)'''.
	self
		sentence: '§6.9.6 a return that is never reached is one'
		program: [ (SentenceTest errorOf: [ SentenceThing returnerThatNeverDoes asSafeCallable ]) ]
		answers: '#InvalidCapture'.
	self
		sentence: '§6.9.7 reflection shows names and nothing else'
		program: [
			| c o |
			o := 5. c := [ :x | x + o ] asSafeCallable.
			{
				c numArgs. c captureNames asArray. SentenceTest errorOf: [ c instVarAt: 1 ].
				SentenceTest errorOf: [ c basicAt: 1 ]. 0 } ]
		answers: '#(1 #(#o) #SubscriptOutOfBounds #OwnershipError 0)'.
	self
		sentence: '§6.9.2 nobody else makes one'
		program: [ { (SentenceTest errorOf: [ SafeCallable new ]). (SentenceTest errorOf: [ SafeCallable basicNew ]) } ]
		answers: '#(#Error #ProtectedObjectError)'.
	self
		sentence: '§6.9.10 one that an aborted transaction made is gone with it'
		program: [
			| s |
			s := SharedStorage size: 1 initial: nil.
			[
				Transaction atomic: [ s at: 1 put: [ 1 ] asSafeCallable. Error signal: 'x' ] ] on: Error do: [ :e | e return: nil ].
			{ s at: 1. Transaction atomic: [ s at: 1 put: [ 7 ] asSafeCallable. (s at: 1) value ]. (s at: 1) value } ]
		answers: '#(nil 7 7)'
]

{ #category : #tests }
SentencesOnProcessesTest >> testTasksAndCancellation [
	"§8, §9."
	self
		sentence: '§8.3 no handler stops a cancellation'
		program: [
			| go t |
			go := SharedStorage size: 2 initial: 0.
			t := Task execute: [
				[
					go at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] on: Exception do: [ :e | go at: 2 put: 7. e return: 1 ] ].
			[ (go at: 1) = 0 ] whileTrue: [ Processor yield ]. t cancel. t awaitOutcome.
			{ t observation isCancelled. go at: 2 } ]
		answers: '#(true 0)'.
	self
		sentence: '§8.11.4 no cancellation is asked for in a transaction, not even of an ended task'
		program: [
			| t c |
			t := Task execute: [ 5 ]. c := t cancellation. t value.
			{
				c isActive. c cancel. 0.
				[ Transaction atomic: [ c cancel ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				[ Transaction atomic: [ t cancel ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				[ Transaction atomic: [ t cancellation ] ] on: TransactionEffectError do: [ :e | e return: #refused ] } last: 3 ]
		answers: '#(#refused #refused #refused)'.
	self
		sentence: '§8.11.4 the capability works in the process that it is passed to'
		program: [
			| go t c |
			go := SharedStorage size: 2 initial: 0.
			t := Task execute: [ go at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ]. c := t cancellation.
			[ (go at: 1) = 0 ] whileTrue: [ Processor yield ]. [ c cancel. 1 ] future value.
			t awaitOutcome isCancelled ]
		answers: 'true'.
	self
		sentence: '§8.11.2 a future and an observation cancel nothing'
		program: [
			| t f |
			t := Task execute: [ 5 ]. f := [ 5 ] future.
			{
				SentenceTest errorOf: [ f cancel ]. t observation respondsTo: #cancel.
				SentenceTest errorOf: [ t observation cancel ] } ]
		answers: '#(#OwnershipError true #OwnershipError)'.
	self
		sentence: '§8.11.6 priorities'
		program: [
			| t |
			t := Task execute: [ 5 ].
			{
				t priority isNil not. SentenceTest errorOf: [ t priority: #nonsense ].
				[ Transaction atomic: [ t priority: t priority ] ] on: TransactionEffectError do: [ :e | e return: #refused ] } ]
		answers: '#(true #InvalidPriority #refused)'.
	self
		sentence: '§9.5 a transfer''s result isn''t observed'
		program: [
			| e |
			e := TransferReceiver new. [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: e.
			{ (e respondsTo: #value). (e respondsTo: #join). (SentenceTest errorOf: [ e awaitOutcome ]) } ]
		answers: '#(false false #MessageNotUnderstood)'.
	self
		sentence: '§27.3 more processes wait than there are workers'
		program: [
			| f |
			f := (1 to: 300) inject: [ 0 ] future into: [ :g :i | [ g value + 1 ] future ]. f value ]
		answers: '300'
]

{ #category : #tests }
SentencesOnProcessesTest >> testTaskScopes [
	"§10."
	self
		sentence: '§10.3 a result can be asked for after the scope'
		program: [
			| var k |
			TaskScope run: [ :s | k := s fork: [ 5 ] ]. k value ]
		answers: '5'.
	self
		sentence: '§10.3 nextSettled answers each child once, and then nil'
		program: [
			TaskScope run: [ :s | | a b n |
				s keepSettled. s keepSettled. a := s fork: [ 1 ]. b := s fork: [ 2 ].
				n := { s nextSettled value + s nextSettled value. s nextSettled }.
				{ n. (SentenceTest errorOf: [ s keepSettled ]) } ] ]
		answers: '#(#(3 nil) #ScopeStateError)'.
	self
		sentence: '§10.3 it has to be declared first'
		program: [ TaskScope run: [ :s | (SentenceTest errorOf: [ s nextSettled ]) ] ]
		answers: '#ScopeStateError'.
	self
		sentence: '§10.5 the owner goes on after it has cancelled its scope'
		program: [
			| a |
			a := TaskScope run: [ :s | | c |
				c := s fork: [ [ true ] whileTrue: [ Processor yield ] ]. s cancel. s join.
				{ s recordedOutcome. s isCancelled. c state. [ c value ] on: NoResult do: [ :e | e return: e isCancelled ] } ].
			a ]
		answers: '#(#cancelledByOwner true #cancelled true)'.
	self
		sentence: '§10.5 a cancelled scope without a child, and one that has settled before'
		program: [
			{
				TaskScope run: [ :s | s cancel. s join. s recordedOutcome ].
				TaskScope run: [ :s | s join. s cancel. s recordedOutcome ] } ]
		answers: '#(#cancelledByOwner #successful)'.
	self
		sentence: '§10.6 none of it in a transaction'
		program: [
			{
				[
					Transaction atomic: [ TaskScope run: [ :s | 1 ] ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				TaskScope run: [ :s |
					#(#join #cancel #keepSettled) collect: [ :m |
						[ Transaction atomic: [ s perform: m ] ] on: TransactionEffectError do: [ :e | e return: #refused ] ] ] } ]
		answers: '#(#refused #(#refused #refused #refused))'.
	self
		sentence: '§10.7 the scope doesn''t cross to a child'
		program: [
			TaskScope run: [ :s | | c |
				c := [
					s fork: [ (SentenceTest errorOf: [ s join ]) ] ] on: BoundaryViolation do: [ :e | e return: #doesNotCross ].
				c ] ]
		answers: '#doesNotCross'.
	self
		sentence: '§10.8 a handler outside gets the scope''s failure, not the body''s error'
		program: [ [ TaskScope run: [ :s | Error signal: 'body' ] ] on: Error do: [ :e | e return: e class name ] ]
		answers: '#ScopeFailure'.
	self
		sentence: '§10.9 what a scope refuses after its exit'
		program: [
			| var k |
			TaskScope run: [ :s | k := s ].
			{
				SentenceTest errorOf: [ k fork: [ 1 ] ]. SentenceTest errorOf: [ k join ].
				SentenceTest errorOf: [ k cancel ]. SentenceTest errorOf: [ k keepSettled ].
				SentenceTest errorOf: [ k nextSettled ]. k state. k recordedOutcome } ]
		answers: '#(#ScopeStateError #ScopeStateError #ScopeStateError #ScopeStateError #ScopeStateError #exited #successful)'
]
