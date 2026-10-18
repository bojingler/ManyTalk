"I am the corpus face of the fault hook of ADR-011 G (spec §27.6.10, the required exhaustion
tests; docs/conformance.md 'Fault injection'). failAt:class:operation:nth:during: installs a
counting governor runtime-wide for the dynamic extent of the block — fail the nth allocation (or
admission step) of the given class (#application, #admission, #settlement, #reporting) at the
given injection point (#beforeCompoundAcceptance, #afterChildAcceptance, #duringFailureEncoding,
#duringTransferCollectionAssembly, #duringNestedLeaseReturn, #afterLevel0EffectPublished,
#duringAggregateConstruction) during the given operation (#childCreate, #endpointCreate,
#escrowPublish, #claim, #abandon, #regionCreate, #sharedStorageCreate, #safeCallableCreate,
#failureEncode, the actor operations #actorSpawn, #actorSend and #actorTurn of ADR-017, or
#any) — evaluates the block and answers whether the governor fired, so an
injection test can never pass vacuously; the governor is removed on every exit of the block,
exception or non-local return included. failAt:class:nth:during: is the form with operation #any.
An unknown symbol or a non-positive nth signals InvalidArgument before any effect.

Only development images carry the hook: a binary built without the cargo feature
fault-injection answers #notAvailable, and a test then records itself as skipped with the
message 'needs feature fault-injection'. I have no instances."
Class {
	#name : #RuntimeFaultInjection,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
RuntimeFaultInjection class >> new [
	^ self shouldNotImplement
]

{ #category : #injecting }
RuntimeFaultInjection class >> failAt: pointSymbol class: classSymbol nth: anInteger during: aBlock [
	"Fail the nth allocation of classSymbol at pointSymbol during any operation while aBlock
	runs; answers whether it fired, or #notAvailable without the feature."
	^ self failAt: pointSymbol class: classSymbol operation: #any nth: anInteger during: aBlock
]

{ #category : #injecting }
RuntimeFaultInjection class >> failAt: pointSymbol class: classSymbol operation: operationSymbol nth: anInteger during: aBlock [
	"Fail the nth allocation of classSymbol at pointSymbol during operationSymbol while aBlock
	runs; answers whether it fired, or #notAvailable without the feature (ADR-011 G)."
	<primitive: #faultInject>
	^ InvalidArgument signal: 'during: needs a block taking no arguments'
]
