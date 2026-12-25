"The common harness of the conformance tests of write-once bindings, process-local bindings and their
initialization rules (Foundation §4.9.3-4.9.5, §6.4); it declares no test of its own.

- A facility every process reaches is allocated in a shared region (once:, local:), as the class
  side's own ones lie in region 0.
- A rule that reads or stores its own binding finds it in a cell (newFlag, cell 1), which the test
  fills once the binding exists.
- Two processes take turns at checkpoints: one reaches a name, the other awaits it (await: records
  nothing). exchange:named:during: declares the names of one test's order, so that the test fails
  unless each was reached. An arrival survives a rollback, so the arrivals a rule makes count its
  evaluations, those of discarded attempts too (arrivalsAt:)."
Class {
	#name : #ConformanceBindingCase,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #support }
ConformanceBindingCase >> once: aBlockOrNil [
	"A write-once binding every process may reach, with aBlockOrNil as its rule."
	^ SharedRegion create allocateDuring: [ WriteOnce rule: aBlockOrNil ]
]

{ #category : #support }
ConformanceBindingCase >> local: aBlock [
	"A process-local binding every process may reach, with aBlock as its rule."
	^ SharedRegion create allocateDuring: [ ProcessLocal fresh: aBlock asSafeCallable ]
]

{ #category : #support }
ConformanceBindingCase >> exchange: names named: aSymbol during: aBlock [
	"Evaluate aBlock, in which the checkpoints names are first reached in this order."
	| script |
	script := ScheduleScript named: aSymbol.
	script sequence: names.
	self runSchedule: script during: aBlock
]
