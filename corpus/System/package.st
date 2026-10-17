"The system globals: Smalltalk (the SystemDictionary of global bindings), Transcript (the
TranscriptStream whose sink is a primitive), the RuntimeDiagnostics namespace of spec §31, and
the stage-2 test harness of ADR-011 A.1 and G: Checkpoint (reach:, await:), ScheduleScript (the
scripted interleavings of the reference executor) and RuntimeFaultInjection (the fault hook of
§27.6.10)."
Package { #name : #System, #requires : [ #'Kernel-Exceptions' ], #globals : { #Smalltalk : #SystemDictionary, #Transcript : #TranscriptStream } }
