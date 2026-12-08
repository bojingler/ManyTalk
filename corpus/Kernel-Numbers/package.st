"The privileged numeric equality domain (spec §1.8): Number, Integer, SmallInteger,
LargeInteger, Fraction, ScaledDecimal (since slice WS-L1a2, the administrator's decision D175)
and Float. One domain-wide equality by exact mathematical value, one compatible hash, and IEEE
comparison as a separate protocol (§1.5). Since slice WS-L1a also Random,
the pseudorandom generator (xoshiro128**, reproducible from seed: everywhere), with a default
generator of the current process's."
Package { #name : #'Kernel-Numbers', #requires : [ #'Kernel-Values' ] }
