"Blocks and compiled code (spec §6.8–6.9): BlockClosure, CompiledMethod, CompiledBlock, the
descriptive CaptureManifest, the capture-and-authority plan CapturePlan with its cascade builder
CapturePlanBuilder and the asCapturePlan conversion (Object, Array; ADR-013), and SafeCallable.
Exception handling on blocks (on:do:, ensure:, ifCurtailed:) is an extension from
Kernel-Exceptions. On the branch TESSERA (ADR-T01 F row H10) a clean closure is taken apart into
its home method, its block's index and its captured values (BlockClosure >> cleanParts) and
rebuilt from them (CompiledMethod >> cleanBlockAt:copying:), the block form of a TESSERA
request."
Package { #name : #'Kernel-Closures', #requires : [ #'Kernel-Processes' ] }
