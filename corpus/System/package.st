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
and ValueClass named:... are System's extensions over the kernel's primitive methods — since slice
WS-K44 over Behavior class >> in:addSelector:withMethod: and in:removeSelector:, which install and
remove without a message to the class, the tools' path. Since M7
(ADR-021 C.1, C.2, C.6, C.7; slice WS-C8.1) the third service is PackageManager, the one writer of
compound code modification: the tools' changes reach it as CodeChange values — MethodSave,
MethodRemoval, PackageDefinition, PackageRemoval, and ClassSave, ClassUpdate and
ClassRemoval, applied since slice WS-C8.2 — through PackageManager apply:, answered with a
CodeChangeResult or refused with a CodeChangeRefusal (signalled as CodeChangeRefused); its turn is
ADR-011's structured-op lock, it owns the package registry, and every change it applies is
published to SystemChangeNotifier as the direct path publishes it; the notifier remembers each
method's last change (lastChangeEpochOf:side:selector:), which is the manager's staleness check.
Since slice WS-C8.2 the manager defines classes of every kind at run time, classifies a proposed
class header (ADR-021 C.4: PackageManager classify:against: answers a Classification — no change,
ordinary, descriptor-changing or refused, with the properties that decide it), applies the
ordinary header changes in place, makes new versions of a class whose descriptor changes (the old
class retired, §28.6.6) and removes classes through Smalltalk removeKey:.
The web browser's code.save and code.removeMethod are one apply: each. StagedConformance (WS-D7.1) is
the image's copy of the staged-conformance statement. Since slice
WS-B7.1 (ADR-021 C.1) the package records live here too: Package, a value with a manifest's name,
requirements, policies and comment, one per manifest in load order, bound by the image builder to
Smalltalk packages (SystemDictionary's sealed class variable Packages) — what PackageManager
(WS-C8.1) starts its registry from and what the in-image compiler reads a class's temporaries
policy from.
Since slice WS-MV1 (ADR-035 K.2, K.3; D140) the notifier is the image's ordered stream — every
record numbered (seq), naming its package and its writer (ChangeJournal writer), the latest 1 024
kept for replay — and holds the dependency registry: CodeAspect values (the models) with
addDependent: and removeDependent:, CodeDependent values (who depends, and the actor or queue told
with update:with:from:), CodeRegistry and CodeRegistryEntry (the table, the notifier's part). The
code-modification primitives' own selectors (primAddSelector:withMethod:, primDefine:, primBind,
primUpdate:, primAt:put:, primRemoveKey:, ValueClass primNamed:…) announce here; the private
primitive methods do not, and the notifier counts what they change as a gap."
Package { #name : #System, #requires : [ #'Kernel-Exceptions' ], #globals : { #Smalltalk : #SystemDictionary, #Transcript : #TranscriptStream } }
