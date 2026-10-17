"Conformance tests for explicit owned regions, allocation domains and registered footprints
(spec §4.12–4.13): all-or-none registration of disjoint ranges (row F-34.3-015), stale range
descriptors after a structural mutation (row F-34.3-016), region creation establishing descriptor
and control together (§4.12.1), and the restoration of the allocation domain on every exit of
allocateDuring: (§4.12.2)."
Package { #name : #'Conformance-Ownership', #requires : [ #SUnit, #'Kernel-Ownership' ] }
