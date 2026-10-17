"Conformance tests of the required exhaustion rows that are stage 2 (spec §27.6.10 rows 1 and 2,
§34.3 'resource failure before escrow publication'; ADR-011 G; docs/conformance.md 'Fault
injection' and 'Stage 2 plan', rows X-27.6.10-01, X-27.6.10-02, F-34.3-027). Each test installs a
counting governor through RuntimeFaultInjection failAt:class:operation:nth:during: for its
scenario's extent and asserts both the required result and that the governor fired, so that no
injection passes vacuously; footprints are compared through RuntimeDiagnostics ledgerCounts. The
rows pass only in an image built with the cargo feature fault-injection (cargo build --release
--features fault-injection -p manytalk); without it the primitive answers #notAvailable and every
test skips (TestCase >> skip:, the results status skipped with the message 'needs feature
fault-injection'), which tools/conformance_results.py never counts as passing."
Package { #name : #'Conformance-Exhaustion', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer', #'Kernel-Ownership' ] }
