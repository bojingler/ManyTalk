"I am the safe description of a failure that crossed a restricted boundary (spec §19.11, §9.5;
ADR-011 C.2, F.2): what the trusted encoder produced at the producer's settlement from the
exception's escape schema with raw slot reads — no accessor, printer or equality method of the
exception ran (§19.11.5, F-34.3-175). I carry the tag name and the schema object that is the
nominal tag identity (§19.11.2, ExceptionEscapeSchema >> tagIdentity), the exception class
name, the delivery mode (#typed, #descriptive or #minimal), the message text, the encoded
fields as (name, value) pairs, the cause chain bounded by the schema's causalLimit
(F-34.3-183), whether a field was omitted or a text, sequence or chain truncated (never claimed
faithful, §19.8), and the §27.6.4 reason and origin when I stand for a minimal failure.

I am a read-only identity object (tag VALUE) admissible for repeated observation (§19.11.10):
every observer may read me and I pass every boundary. A typed delivery reconstructs a fresh,
non-resumable exception from me (§19.11.8); a descriptive or minimal one signals
IndependentFailure carrying me (F-34.3-182). Created by the runtime only
(mt_core::layout::failure_description, AllocationClass Reporting); the accessors, schema
included, arrive with the M2 corpus stream (ADR-011 H.1)."
Class {
	#name : #FailureDescription,
	#superclass : #IdentityObject,
	#instVars : [ 'tag', 'schema', 'className', 'delivery', 'messageText', 'fields', 'causes', 'omitted', 'truncated', 'reason', 'origin' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
FailureDescription class >> new [
	"Descriptions are produced by the trusted encoder at settlement, never created directly."
	^ self shouldNotImplement
]
