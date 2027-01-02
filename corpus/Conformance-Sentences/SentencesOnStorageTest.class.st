"Sentences of the specification on storage and authority (§4) that no row of the conformance matrix asks for; see SentenceTest."
Class {
	#name : #SentencesOnStorageTest,
	#superclass : #SentenceTest,
	#category : 'Conformance-Sentences'
}

{ #category : #tests }
SentencesOnStorageTest >> testRegionsAndFootprints [
	"§4.9 to §4.13."
	self
		sentence: '§4.9 the name of a process stays after a rollback'
		program: [
			[
				Transaction atomic: [ Processor activeProcess name: 'inside'. Error signal: 'x' ] ] on: Error do: [ :e | e return: nil ].
			Processor activeProcess name = 'inside' ]
		answers: 'true'.
	self
		sentence: '§4.9.5 the rule of a write-once binding has no external effect'
		program: [
			| w |
			w := WriteOnce rule: [ OwnedRegion create. 5 ].
			{ [ w value ] on: TransactionEffectError do: [ :e | e return: #refused ]. w isBound } ]
		answers: '#(#refused false)'.
	self
		sentence: '§4.11.4 a missing capability is told before the transaction''s refusal'
		program: [
			{
				[
					Transaction atomic: [ OrderedCollection new whenUnreachableDo: [ 1 ] ] ] on: CapabilityUnavailable do: [ :e | e return: #capability ].
				[
					Transaction atomic: [ Transaction atomicWaiting: [ 1 ] ] ] on: CapabilityUnavailable do: [ :e | e return: #capability ] } ]
		answers: '#(#capability #capability)'.
	self
		sentence: '§4.12.2 the domain comes back however the block is left'
		program: [
			| r a b |
			r := OwnedRegion create. a := AllocationDomain current.
			[ r allocateDuring: [ Error signal: 'x' ] ] on: Error do: [ :e | e return: nil ].
			b := AllocationDomain current == a.
			#(1) do: [ :i | [ r allocateDuring: [ [ :k | k value ] value: [ 1 ] ] ] value ].
			{ b. AllocationDomain current == a } ]
		answers: '#(true true)'.
	self
		sentence: '§4.12.2 an attempt allocates where its process did'
		program: [
			| r n here attempt |
			n := SharedStorage size: 1 initial: 0. r := OwnedRegion create.
			here := [ :o | [ (OwnedRegion containing: o) descriptor = r descriptor ] on: OwnershipError do: [ :e | e return: #none ] ].
			attempt := [ Transaction atomic: [ | o | o := OrderedCollection new. n at: 1 put: 1. { here value: o. o } ] ].
			{ r allocateDuring: [ | both | both := attempt value. { both first. here value: both last } ]. attempt value first } ]
		answers: '#(#(true true) #none)'.
	self
		sentence: '§4.12.2 who holds a region read-only allocates nothing in it'
		program: [
			| r w |
			r := SharedRegion create. w := r control wholeRegionFootprint.
			TaskScope run: [ :s | | c |
				c := s fork: [
					SentenceTest errorOf: [ r allocateDuring: [ OrderedCollection new ] ] ] under: (BorrowRequest readOnly: w).
				s join. c value ] ]
		answers: '#AccessSuspended'.
	self
		sentence: '§4.12.2 who holds it exclusively does'
		program: [
			| r w |
			r := SharedRegion create. w := r control wholeRegionFootprint.
			TaskScope run: [ :s | | c |
				c := s fork: [
					SentenceTest errorOf: [ r allocateDuring: [ OrderedCollection new ] ] ] under: (BorrowRequest exclusive: w).
				s join. c value ] ]
		answers: '#none'.
	self
		sentence: '§4.13.2 nothing is registered in a sealed region'
		program: [
			| r o |
			r := OwnedRegion create. o := r allocateDuring: [ OrderedCollection new ]. TransferUnit define: r.
			SentenceTest errorOf: [ r registerSubregionContaining: { o } ] ]
		answers: '#RegionSealed'.
	self
		sentence: '§4.13.5 a range outlives the subregion that it was registered beside'
		program: [
			| r o s g |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 5 ].
			s := r registerSubregionContaining: { o }. g := r registerRangeOf: o from: 1 length: 2.
			r unregister: s.
			{ s isValid. g isValid. (r registerSubregionContaining: { o }) isValid. s isValid. g isValid } ]
		answers: '#(false true true false true)'.
	self
		sentence: '§4.13.5 no registration ends in a transaction'
		program: [
			| r o s |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 5 ].
			s := r registerSubregionContaining: { o }.
			{
				[ Transaction atomic: [ r unregister: s ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				s isValid } ]
		answers: '#(#refused true)'.
	self
		sentence: '§4.13.5 a request with an ended registration is refused'
		program: [
			| r o s |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 5 ].
			s := r registerSubregionContaining: { o }. r unregister: s.
			TaskScope run: [ :c | (SentenceTest errorOf: [ c fork: [ 1 ] under: (BorrowRequest exclusive: s) ]) ] ]
		answers: '#InvalidFootprint'
]

{ #category : #tests }
SentencesOnStorageTest >> testSharedStorageAndRegions [
	"§4.14."
	self
		sentence: '§4.14.2 the authority is checked before the index and the value'
		program: [
			| s |
			s := (SharedStorage size: 1 initial: 0) readOnly.
			{
				SentenceTest errorOf: [ s at: 1 put: OrderedCollection new ].
				SentenceTest errorOf: [ s at: 9 put: 1 ]. SentenceTest errorOf: [ s at: 9 ]. s readOnly isReadOnly } ]
		answers: '#(#OwnershipError #OwnershipError #SubscriptOutOfBounds true)'.
	self
		sentence: '§4.14.2 nobody waits for the return of a grant of its own'
		program: [
			| m w |
			m := SharedStorage managedSize: 1 initial: 0. w := m readWrite.
			TaskScope run: [ :s | | c |
				c := s fork: [
					#(1) parallelCollect: [ :i | (SentenceTest errorOf: [ w awaitAt: 1 ]) ] ] under: (BorrowRequest exclusive: m footprint).
				s join. c value first ] ]
		answers: '#AccessSuspended'.
	self
		sentence: '§4.14.3 storage outlives who has made it'
		program: [
			| t |
			t := Task execute: [ | m | m := SharedStorage managedSize: 1 initial: 7. m readWrite ]. t value at: 1 ]
		answers: '7'.
	self
		sentence: '§4.14.5 an exception is never an object of a shared region'
		program: [
			| r e |
			r := SharedRegion create. e := Error new messageText: 'x'; yourself.
			{
				r allocateDuring: [
					[ (Array with: 1) at: 1 put: e copy. #ok ] on: BoundaryViolation do: [ :b | b return: #refused ] ].
				r allocateDuring: [ [ (Array new: 1) at: 1 put: 1. #ok ] value ] } ]
		answers: '#(#refused #ok)'.
	self
		sentence: '§4.14.5 nor is one that is made by reflection'
		program: [
			| r |
			r := SharedRegion create.
			r allocateDuring: [ | e |
				e := Error basicNew. e messageText: OrderedCollection new printString.
				[ (Array new: 1) at: 1 put: e. #ok ] on: BoundaryViolation do: [ :b | b return: #refused ] ] ]
		answers: '#refused'.
	self
		sentence: '§4.14.5 a block takes the waiting along only while the selection lasts'
		program: [
			| b r o w |
			r := SharedRegion create. o := r allocateDuring: [ Array new: 1 ]. w := r control wholeRegionFootprint.
			b := SharedRegion awaitAccessDuring: [ [ o at: 1 ] ].
			TaskScope run: [ :s | | flag c x |
				flag := SharedStorage size: 2 initial: 0.
				c := s fork: [
					flag at: 1 put: 1. [ (flag at: 2) = 0 ] whileTrue: [ Processor yield ] ] under: (BorrowRequest exclusive: w).
				[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. x := SentenceTest errorOf: [ b value ].
				flag at: 2 put: 1. s join. x ] ]
		answers: '#AccessSuspended'
]

{ #category : #tests }
SentencesOnStorageTest >> testLeases [
	"§4.15, §4.16, §4.21 to §4.23."
	self
		sentence: '§4.15.2 a read-only lease lends nothing exclusively'
		program: [
			| r o f |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 2 ].
			f := r registerRangeOf: o from: 1 length: 2.
			TaskScope run: [ :s | | c |
				c := s fork: [
					TaskScope run: [ :t | (SentenceTest errorOf: [ t fork: [ 1 ] under: (BorrowRequest exclusive: f) ]) ] ] under: (BorrowRequest readOnly: f delegation: #readOnly).
				s join. c value ] ]
		answers: '#OwnershipError'.
	self
		sentence: '§4.15.2 a lease without delegation lends nothing on'
		program: [
			| r o f |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 2 ].
			f := r registerRangeOf: o from: 1 length: 2.
			TaskScope run: [ :s | | c |
				c := s fork: [
					TaskScope run: [ :t | (SentenceTest errorOf: [ t fork: [ 1 ] under: (BorrowRequest readOnly: f) ]) ] ] under: (BorrowRequest exclusive: f delegation: #none).
				s join. c value ] ]
		answers: '#OwnershipError'.
	self
		sentence: '§4.16.1 a second return does nothing, and none is made in a transaction'
		program: [
			| r o f |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 2 ].
			f := r registerRangeOf: o from: 1 length: 2.
			TaskScope run: [ :s | | c |
				c := s fork: [ :a | | l |
					l := a leases first. l return. l return.
					{
						l isReturned.
						[ Transaction atomic: [ l return. #ok ] ] on: TransactionEffectError do: [ :e | e return: #refused ] } ] under: (BorrowRequest exclusive: f).
				s join. c value ] ]
		answers: '#(true #refused)'.
	self
		sentence: '§4.21.2 a shared region is the destination of no allocation lease'
		program: [
			| r |
			r := SharedRegion create.
			TaskScope run: [ :s |
				SentenceTest errorOf: [ s fork: [ 1 ] under: (AllocationRequest into: r named: #growth) ] ] ]
		answers: '#OwnershipError'.
	self
		sentence: '§4.21.4 a default lease is asked of who has one'
		program: [
			{
				TaskScope run: [ :s | | c |
					c := s fork: [
						SentenceTest errorOf: [ AllocationDomain defaultLease ] ] under: AllocationRequest private.
					s join. c value ].
				SentenceTest errorOf: [ AllocationDomain defaultLease ] } ]
		answers: '#(#OwnershipError #OwnershipError)'.
	self
		sentence: '§4.21.9 a default lease isn''t returned'
		program: [
			TaskScope run: [ :s | | c |
				c := s fork: [
					{
						SentenceTest errorOf: [ AllocationDomain defaultLease return ].
						OrderedCollection new notNil.
						[
							Transaction atomic: [ AllocationDomain defaultLease return ] ] on: TransactionEffectError do: [ :e | e return: #refused ] } ].
				s join. c value ] ]
		answers: '#(#OwnershipError true #refused)'.
	self
		sentence: '§4.21.9 nor one that is selected, and a returned one allocates nothing'
		program: [
			| r |
			r := OwnedRegion create.
			TaskScope run: [ :s | | c |
				c := s fork: [ :a | | g var n x |
					g := a allocationNamed: #growth.
					x := g allocateDuring: [ n := Array new: 1. (SentenceTest errorOf: [ g return ]) ]. g return.
					g return.
					{
						x. SentenceTest errorOf: [ n at: 1 ]. SentenceTest errorOf: [ g allocateDuring: [ 1 ] ].
						g isReturned } ] under: (AllocationRequest into: r named: #growth).
				s join. c value ] ]
		answers: '#(#OwnershipError #OwnershipError #OwnershipError true)'.
	self
		sentence: '§4.22.2 a lease that can''t be delegated gives no child one'
		program: [
			| r |
			r := OwnedRegion create.
			TaskScope run: [ :s | | c |
				c := s fork: [ :a | | g |
					g := a allocationNamed: #growth.
					g allocateDuring: [
						TaskScope run: [ :t | | x d |
							x := SentenceTest errorOf: [
								t fork: [ 1 ] under: (AllocationRequest fromLease: g named: #deep) ].
							d := t fork: [ (SentenceTest errorOf: [ AllocationDomain defaultLease ]) ]. t join.
							{ x. d value } ] ] ] under: (AllocationRequest into: r named: #growth) nondelegable.
				s join. c value asArray ] ]
		answers: '#(#OwnershipError #OwnershipError)'.
	self
		sentence: '§4.23 temporary footprints'
		program: [
			| r o |
			r := OwnedRegion create. o := r allocateDuring: [ Array new: 4 ].
			TaskScope run: [ :s | | c |
				c := s fork: [ :a | | g b f h |
					g := a allocationNamed: #growth. b := g allocateDuring: [ Array new: 4 ].
					f := g temporaryDisjointRangesOf: b specifications: #( #(1 2) #(3 2) ). h := f first.
					h release.
					{
						SentenceTest errorOf: [ g temporaryDisjointRangesOf: (Array new: 4) specifications: #( #(1 2) ) ].
						SentenceTest errorOf: [ g temporaryDisjointRangesOf: b specifications: #( #(1 2) #(2 2) ) ].
						SentenceTest errorOf: [ g temporaryDisjointRangesOf: b specifications: #( #(1 9) ) ].
						h isValid. f last isValid. g return isNil. f last isValid } ] under: (AllocationRequest into: r named: #growth).
				s join. c value asArray ] ]
		answers: '#(#InvalidFootprint #InvalidFootprint #InvalidFootprint false true false false)'
]

{ #category : #tests }
SentencesOnStorageTest >> testTransferUnits [
	"§4.17 to §4.20, §33.5."
	self
		sentence: '§4.17.1 a unit is defined once, and not in a transaction'
		program: [
			| r |
			r := OwnedRegion create.
			{
				[
					Transaction atomic: [ TransferUnit define: r ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				(TransferUnit define: r) isSealed. SentenceTest errorOf: [ TransferUnit define: r ] } ]
		answers: '#(#refused true #RegionSealed)'.
	self
		sentence: '§4.18.2 a block or an exception is no root'
		program: [
			| r u |
			r := OwnedRegion create. u := TransferUnit define: r.
			{
				SentenceTest errorOf: [ TransferResult root: [ 1 ] unit: u ].
				SentenceTest errorOf: [ TransferArgument root: [ 1 ] unit: u ].
				SentenceTest errorOf: [ TransferArgument root: Error new unit: u ] } ]
		answers: '#(#BoundaryViolation #BoundaryViolation #BoundaryViolation)'.
	self
		sentence: '§4.19 what each state of an endpoint refuses'
		program: [
			| e |
			e := TransferReceiver new. [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: e.
			[ e isReady ] whileFalse: [ Processor yield ].
			{
				[ Transaction atomic: [ e claim ] ] on: TransactionEffectError do: [ :x | x return: #refused ].
				SentenceTest errorOf: [ e region ]. e claim size. SentenceTest errorOf: [ e claim ].
				(e region) class name. SentenceTest errorOf: [ e abandon ] } ]
		answers: '#(#refused #TransferStateError 1 #AlreadyClaimed #OwnedRegion #TransferStateError)'.
	self
		sentence: '§4.20 an endpoint is abandoned once'
		program: [
			| e f |
			e := TransferReceiver new. [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: e.
			[ e isReady ] whileFalse: [ Processor yield ]. f := TransferReceiver new.
			[ Error signal: 'no' ] futureTransferTo: f. [ f isFailed ] whileFalse: [ Processor yield ]. f abandon.
			{
				[ Transaction atomic: [ e abandon ] ] on: TransactionEffectError do: [ :x | x return: #refused ].
				(e abandon) state. (e abandon) state. f state } ]
		answers: '#(#refused #abandoned #abandoned #failed)'.
	self
		sentence: '§33.5 build: leaves the domain as it was'
		program: [
			| a |
			a := AllocationDomain current.
			{
				[
					Transaction atomic: [ TransferResult build: [ 1 ] ] ] on: TransactionEffectError do: [ :e | e return: #refused ].
				[ TransferResult build: [ Error signal: 'x' ] ] on: Error do: [ :e | e return: #failed ].
				a == AllocationDomain current } ]
		answers: '#(#refused #failed true)'
]
