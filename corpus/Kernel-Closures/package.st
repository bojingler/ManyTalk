"Blocks and compiled code (spec §6.8–6.9): BlockClosure, CompiledMethod, CompiledBlock, the
descriptive CaptureManifest, the capture-and-authority plan CapturePlan with its cascade builder
CapturePlanBuilder and the asCapturePlan conversion (Object, Array; ADR-013), and SafeCallable.
Exception handling on blocks (on:do:, ensure:, ifCurtailed:) is an extension from
Kernel-Exceptions."
Package { #name : #'Kernel-Closures', #requires : [ #'Kernel-Processes' ] }
