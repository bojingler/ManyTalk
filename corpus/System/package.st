"The system globals: Smalltalk (the SystemDictionary of global bindings), Transcript (the
TranscriptStream, façade of the Transcript service), the RuntimeDiagnostics namespace of spec §31,
and the stage-2 test harness of ADR-011 A.1 and G: Checkpoint (reach:, await:), ScheduleScript
(the scripted interleavings of the reference executor) and RuntimeFaultInjection (the fault hook
of §27.6.10). Since M3 the system services of ADR-014 §5 are actors the boot phase spawns and the
image carries idle (ADR-017 J, H): TranscriptService (the transcript: output as one-way messages,
written to the hosting tool's device and offered to subscribers; the default reporter of actor
failures) and SystemChangeNotifier (immutable SystemChange records of every code modification,
offered to subscribers), each reached through a sealed class variable and sharing the subscriber
list ServiceSubscribers (actor references and SharedQueues, never blocks). The code-modification
methods announce their changes from here: Behavior >> addSelector:withMethod: and removeSelector:
and ValueClass named:... are System's extensions over the kernel's primitive methods. Since slice
WS-B7.1 (ADR-021 C.1) the package records live here too: Package, a value with a manifest's name,
requirements, policies and comment, one per manifest in load order, bound by the image builder to
Smalltalk packages (SystemDictionary's sealed class variable Packages) — what PackageManager
(WS-C8.1) starts its registry from and what the in-image compiler reads a class's temporaries
policy from."
Package { #name : #System, #requires : [ #'Kernel-Exceptions' ], #globals : { #Smalltalk : #SystemDictionary, #Transcript : #TranscriptStream } }
