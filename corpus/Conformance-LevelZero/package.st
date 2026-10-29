"The conformance tests of restricted Level 0 (stage 7; ADR-022 F.5, K.2, K.3; spec §21–26, §34.3),
which run under manytalk --level0 and skip without it. Slice WS-L1.1 writes the one its mechanism
needs before WS-D8.1's skeletons of the package merge: LevelZeroHashTest's sunit leg of
F-34.3-191, the identity hash observed inside a speculative attempt and found again after its
acceptance. WS-D8.1's skeletons (the other legs, the rows' links, the stage-7 plan) supersede this
file and keep the leg."
Package { #name : #'Conformance-LevelZero', #requires : [ #SUnit, #System, #'Kernel-Collections' ] }
